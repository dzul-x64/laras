//! Narrow ELF64 relocatable object writer (`ET_REL`, `EM_X86_64`) and validator.
use alloc::vec;
use alloc::vec::Vec;

pub const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
pub const ELFCLASS64: u8 = 2;
pub const ELFDATA2LSB: u8 = 1;
pub const EV_CURRENT: u8 = 1;
pub const ET_REL: u16 = 1;
pub const EM_X86_64: u16 = 62;

pub const SHT_NULL: u32 = 0;
pub const SHT_PROGBITS: u32 = 1;
pub const SHT_SYMTAB: u32 = 2;
pub const SHT_STRTAB: u32 = 3;

pub const SHF_ALLOC: u64 = 0x2;
pub const SHF_EXECINSTR: u64 = 0x4;

pub const STB_GLOBAL: u8 = 1;
pub const STT_FUNC: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElfError {
    TooShort,
    BadMagic,
    NotElf64Little,
    BadType(u16),
    BadMachine(u16),
    BadHeaderSizes,
    TruncatedSectionTable,
    SectionOutOfBounds(usize),
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}
fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}
fn push_u64(buf: &mut Vec<u8>, v: u64) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}
fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn read_u64(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

fn align8(buf: &mut Vec<u8>) {
    while buf.len() % 8 != 0 {
        buf.push(0);
    }
}

/// Write a section header (64 bytes).
#[allow(clippy::too_many_arguments)]
fn push_shdr(
    buf: &mut Vec<u8>,
    sh_name: u32,
    sh_type: u32,
    sh_flags: u64,
    sh_addr: u64,
    sh_offset: u64,
    sh_size: u64,
    sh_link: u32,
    sh_info: u32,
    sh_addralign: u64,
    sh_entsize: u64,
) {
    push_u32(buf, sh_name);
    push_u32(buf, sh_type);
    push_u64(buf, sh_flags);
    push_u64(buf, sh_addr);
    push_u64(buf, sh_offset);
    push_u64(buf, sh_size);
    push_u32(buf, sh_link);
    push_u32(buf, sh_info);
    push_u64(buf, sh_addralign);
    push_u64(buf, sh_entsize);
}

/// Emit a narrow, deterministic ELF64 relocatable object file (`.o`) containing
/// a single `.text` section and a single global function symbol `sym_name`.
pub fn emit_elf64_rel(text: &[u8], sym_name: &str) -> Vec<u8> {
    // Sections:
    // 0: NULL
    // 1: .text
    // 2: .shstrtab
    // 3: .strtab
    // 4: .symtab
    let mut shstrtab = vec![0u8];
    let name_text = shstrtab.len() as u32;
    shstrtab.extend_from_slice(b".text\0");
    let name_shstrtab = shstrtab.len() as u32;
    shstrtab.extend_from_slice(b".shstrtab\0");
    let name_strtab = shstrtab.len() as u32;
    shstrtab.extend_from_slice(b".strtab\0");
    let name_symtab = shstrtab.len() as u32;
    shstrtab.extend_from_slice(b".symtab\0");

    let mut strtab = vec![0u8];
    let sym_name_off = strtab.len() as u32;
    strtab.extend_from_slice(sym_name.as_bytes());
    strtab.push(0);

    // .symtab: 1 null symbol + 1 global func symbol in .text (shndx=1)
    let mut symtab = vec![0u8; 24];
    push_u32(&mut symtab, sym_name_off); // st_name
    symtab.push((STB_GLOBAL << 4) | STT_FUNC); // st_info
    symtab.push(0); // st_other
    push_u16(&mut symtab, 1); // st_shndx = .text
    push_u64(&mut symtab, 0); // st_value
    push_u64(&mut symtab, text.len() as u64); // st_size

    let mut buf = vec![0u8; 64]; // reserve ELF header

    let text_off = buf.len() as u64;
    buf.extend_from_slice(text);
    align8(&mut buf);

    let shstrtab_off = buf.len() as u64;
    buf.extend_from_slice(&shstrtab);
    align8(&mut buf);

    let strtab_off = buf.len() as u64;
    buf.extend_from_slice(&strtab);
    align8(&mut buf);

    let symtab_off = buf.len() as u64;
    buf.extend_from_slice(&symtab);
    align8(&mut buf);

    let shoff = buf.len() as u64;
    // 0: NULL
    push_shdr(&mut buf, 0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0);
    // 1: .text
    push_shdr(
        &mut buf,
        name_text,
        SHT_PROGBITS,
        SHF_ALLOC | SHF_EXECINSTR,
        0,
        text_off,
        text.len() as u64,
        0,
        0,
        16,
        0,
    );
    // 2: .shstrtab
    push_shdr(
        &mut buf,
        name_shstrtab,
        SHT_STRTAB,
        0,
        0,
        shstrtab_off,
        shstrtab.len() as u64,
        0,
        0,
        1,
        0,
    );
    // 3: .strtab
    push_shdr(
        &mut buf,
        name_strtab,
        SHT_STRTAB,
        0,
        0,
        strtab_off,
        strtab.len() as u64,
        0,
        0,
        1,
        0,
    );
    // 4: .symtab (sh_link=3 .strtab, sh_info=1 first global sym, sh_entsize=24)
    push_shdr(
        &mut buf,
        name_symtab,
        SHT_SYMTAB,
        0,
        0,
        symtab_off,
        symtab.len() as u64,
        3,
        1,
        8,
        24,
    );

    // Fill ELF64 header (64 bytes)
    buf[0..4].copy_from_slice(&ELF_MAGIC);
    buf[4] = ELFCLASS64;
    buf[5] = ELFDATA2LSB;
    buf[6] = EV_CURRENT;
    // e_type = ET_REL (1)
    buf[16..18].copy_from_slice(&ET_REL.to_le_bytes());
    // e_machine = EM_X86_64 (62)
    buf[18..20].copy_from_slice(&EM_X86_64.to_le_bytes());
    // e_version = 1
    buf[20..24].copy_from_slice(&1u32.to_le_bytes());
    // e_entry = 0
    // e_phoff = 0
    // e_shoff
    buf[40..48].copy_from_slice(&shoff.to_le_bytes());
    // e_flags = 0
    // e_ehsize = 64
    buf[52..54].copy_from_slice(&64u16.to_le_bytes());
    // e_phentsize = 0, e_phnum = 0
    // e_shentsize = 64
    buf[58..60].copy_from_slice(&64u16.to_le_bytes());
    // e_shnum = 5
    buf[60..62].copy_from_slice(&5u16.to_le_bytes());
    // e_shstrndx = 2
    buf[62..64].copy_from_slice(&2u16.to_le_bytes());

    buf
}

/// Validate ELF64 relocatable object header and section bounds independently.
pub fn validate_elf64_rel(bytes: &[u8]) -> Result<(), ElfError> {
    if bytes.len() < 64 {
        return Err(ElfError::TooShort);
    }
    if bytes[0..4] != ELF_MAGIC {
        return Err(ElfError::BadMagic);
    }
    if bytes[4] != ELFCLASS64 || bytes[5] != ELFDATA2LSB || bytes[6] != EV_CURRENT {
        return Err(ElfError::NotElf64Little);
    }
    let e_type = read_u16(bytes, 16);
    if e_type != ET_REL {
        return Err(ElfError::BadType(e_type));
    }
    let e_machine = read_u16(bytes, 18);
    if e_machine != EM_X86_64 {
        return Err(ElfError::BadMachine(e_machine));
    }
    let e_ehsize = read_u16(bytes, 52);
    let e_shentsize = read_u16(bytes, 58);
    let e_shnum = read_u16(bytes, 60) as usize;
    let e_shoff = read_u64(bytes, 40) as usize;
    if e_ehsize != 64 || e_shentsize != 64 {
        return Err(ElfError::BadHeaderSizes);
    }
    let sh_end = e_shoff
        .checked_add(e_shnum.checked_mul(64).ok_or(ElfError::TruncatedSectionTable)?)
        .ok_or(ElfError::TruncatedSectionTable)?;
    if sh_end > bytes.len() {
        return Err(ElfError::TruncatedSectionTable);
    }
    for i in 0..e_shnum {
        let base = e_shoff + i * 64;
        let sh_type = read_u32(bytes, base + 4);
        if sh_type == SHT_NULL {
            continue;
        }
        let off = read_u64(bytes, base + 24) as usize;
        let sz = read_u64(bytes, base + 32) as usize;
        let end = off.checked_add(sz).ok_or(ElfError::SectionOutOfBounds(i))?;
        if end > bytes.len() {
            return Err(ElfError::SectionOutOfBounds(i));
        }
    }
    Ok(())
}
