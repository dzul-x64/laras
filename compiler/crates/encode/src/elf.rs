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

pub const SHT_RELA: u32 = 4;
pub const SHF_WRITE: u64 = 0x1;
pub const STB_LOCAL: u8 = 0;
pub const STT_NOTYPE: u8 = 0;
pub const STT_OBJECT: u8 = 1;
pub const STT_SECTION: u8 = 3;
pub const SHN_UNDEF: u16 = 0;
pub const R_X86_64_PC32: u32 = 2;
pub const R_X86_64_PLT32: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymSection {
    Undef,
    Text,
    Rodata,
    Data,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymDef {
    pub name: alloc::string::String,
    pub section: SymSection,
    pub offset: u64,
    pub size: u64,
    pub global: bool,
    pub is_func: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelocSpec {
    pub offset: u64,
    pub sym_name: alloc::string::String,
    pub r_type: u32,
    pub addend: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectSpec {
    pub text: Vec<u8>,
    pub rodata: Vec<u8>,
    pub data: Vec<u8>,
    pub symbols: Vec<SymDef>,
    pub relocs: Vec<RelocSpec>,
}

fn push_i64(buf: &mut Vec<u8>, v: i64) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_sym(
    buf: &mut Vec<u8>,
    st_name: u32,
    st_info: u8,
    st_other: u8,
    st_shndx: u16,
    st_value: u64,
    st_size: u64,
) {
    push_u32(buf, st_name);
    buf.push(st_info);
    buf.push(st_other);
    push_u16(buf, st_shndx);
    push_u64(buf, st_value);
    push_u64(buf, st_size);
}

/// Emit a full multi-section deterministic ELF64 `ET_REL` object with
/// `.text`, optional `.rodata`, optional `.data`, optional `.rela.text`,
/// `.note.GNU-stack`, `.symtab`, `.strtab`, and `.shstrtab`.
pub fn emit_elf64_rel_full(spec: &ObjectSpec) -> Vec<u8> {
    let mut shstrtab: Vec<u8> = vec![0];
    let mut add_shname = |s: &str| -> u32 {
        let off = shstrtab.len() as u32;
        shstrtab.extend_from_slice(s.as_bytes());
        shstrtab.push(0);
        off
    };
    let mut strtab: Vec<u8> = vec![0];
    let mut add_str = |s: &str| -> u32 {
        let off = strtab.len() as u32;
        strtab.extend_from_slice(s.as_bytes());
        strtab.push(0);
        off
    };

    let mut next_idx: u16 = 2;
    let rodata_idx = if !spec.rodata.is_empty() {
        let i = next_idx;
        next_idx += 1;
        Some(i)
    } else {
        None
    };
    let data_idx = if !spec.data.is_empty() {
        let i = next_idx;
        next_idx += 1;
        Some(i)
    } else {
        None
    };
    let rela_idx = if !spec.relocs.is_empty() {
        let i = next_idx;
        next_idx += 1;
        Some(i)
    } else {
        None
    };
    let _gnu_stack_idx = next_idx;
    next_idx += 1;
    let symtab_idx = next_idx;
    next_idx += 1;
    let strtab_idx = next_idx;
    next_idx += 1;
    let shstrtab_idx = next_idx;
    next_idx += 1;
    let shnum = next_idx;

    let shn_text: u16 = 1;
    let map_sec = |s: SymSection| -> u16 {
        match s {
            SymSection::Undef => SHN_UNDEF,
            SymSection::Text => shn_text,
            SymSection::Rodata => rodata_idx.unwrap_or(SHN_UNDEF),
            SymSection::Data => data_idx.unwrap_or(SHN_UNDEF),
        }
    };

    let mut locals: Vec<&SymDef> = Vec::new();
    let mut globals: Vec<&SymDef> = Vec::new();
    for s in &spec.symbols {
        if s.global {
            globals.push(s);
        } else {
            locals.push(s);
        }
    }

    let mut sym_index_by_name: Vec<(alloc::string::String, u32)> = Vec::new();
    let mut symtab: Vec<u8> = Vec::new();
    push_sym(&mut symtab, 0, 0, 0, SHN_UNDEF, 0, 0);
    let mut cur_sym_idx: u32 = 1;

    push_sym(&mut symtab, 0, (STB_LOCAL << 4) | STT_SECTION, 0, shn_text, 0, 0);
    cur_sym_idx += 1;
    if let Some(ri) = rodata_idx {
        push_sym(&mut symtab, 0, (STB_LOCAL << 4) | STT_SECTION, 0, ri, 0, 0);
        cur_sym_idx += 1;
    }
    if let Some(di) = data_idx {
        push_sym(&mut symtab, 0, (STB_LOCAL << 4) | STT_SECTION, 0, di, 0, 0);
        cur_sym_idx += 1;
    }

    for s in &locals {
        let name_off = add_str(&s.name);
        let st_type = if s.is_func {
            STT_FUNC
        } else if s.section == SymSection::Undef {
            STT_NOTYPE
        } else {
            STT_OBJECT
        };
        push_sym(
            &mut symtab,
            name_off,
            (STB_LOCAL << 4) | st_type,
            0,
            map_sec(s.section),
            s.offset,
            s.size,
        );
        sym_index_by_name.push((s.name.clone(), cur_sym_idx));
        cur_sym_idx += 1;
    }

    let first_global = cur_sym_idx;
    for s in &globals {
        let name_off = add_str(&s.name);
        let st_type = if s.is_func {
            STT_FUNC
        } else if s.section == SymSection::Undef {
            STT_NOTYPE
        } else {
            STT_OBJECT
        };
        push_sym(
            &mut symtab,
            name_off,
            (STB_GLOBAL << 4) | st_type,
            0,
            map_sec(s.section),
            s.offset,
            s.size,
        );
        sym_index_by_name.push((s.name.clone(), cur_sym_idx));
        cur_sym_idx += 1;
    }

    let mut rela_text: Vec<u8> = Vec::new();
    for r in &spec.relocs {
        let sym_idx = sym_index_by_name
            .iter()
            .find(|(n, _)| n == &r.sym_name)
            .map(|(_, i)| *i)
            .unwrap_or(0);
        let r_info = ((sym_idx as u64) << 32) | (r.r_type as u64);
        push_u64(&mut rela_text, r.offset);
        push_u64(&mut rela_text, r_info);
        push_i64(&mut rela_text, r.addend);
    }

    let name_text = add_shname(".text");
    let name_rodata = if rodata_idx.is_some() {
        add_shname(".rodata")
    } else {
        0
    };
    let name_data = if data_idx.is_some() {
        add_shname(".data")
    } else {
        0
    };
    let name_rela = if rela_idx.is_some() {
        add_shname(".rela.text")
    } else {
        0
    };
    let name_gnu_stack = add_shname(".note.GNU-stack");
    let name_symtab = add_shname(".symtab");
    let name_strtab = add_shname(".strtab");
    let name_shstrtab = add_shname(".shstrtab");

    let mut buf = vec![0u8; 64];
    let text_off = buf.len() as u64;
    buf.extend_from_slice(&spec.text);

    let rodata_off = if !spec.rodata.is_empty() {
        align8(&mut buf);
        let o = buf.len() as u64;
        buf.extend_from_slice(&spec.rodata);
        o
    } else {
        0
    };

    let data_off = if !spec.data.is_empty() {
        align8(&mut buf);
        let o = buf.len() as u64;
        buf.extend_from_slice(&spec.data);
        o
    } else {
        0
    };

    let rela_off = if !rela_text.is_empty() {
        align8(&mut buf);
        let o = buf.len() as u64;
        buf.extend_from_slice(&rela_text);
        o
    } else {
        0
    };

    align8(&mut buf);
    let symtab_off = buf.len() as u64;
    buf.extend_from_slice(&symtab);

    let strtab_off = buf.len() as u64;
    buf.extend_from_slice(&strtab);

    let shstrtab_off = buf.len() as u64;
    buf.extend_from_slice(&shstrtab);

    align8(&mut buf);
    let shoff = buf.len() as u64;

    push_shdr(&mut buf, 0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0);
    push_shdr(
        &mut buf,
        name_text,
        SHT_PROGBITS,
        SHF_ALLOC | SHF_EXECINSTR,
        0,
        text_off,
        spec.text.len() as u64,
        0,
        0,
        16,
        0,
    );
    if rodata_idx.is_some() {
        push_shdr(
            &mut buf,
            name_rodata,
            SHT_PROGBITS,
            SHF_ALLOC,
            0,
            rodata_off,
            spec.rodata.len() as u64,
            0,
            0,
            8,
            0,
        );
    }
    if data_idx.is_some() {
        push_shdr(
            &mut buf,
            name_data,
            SHT_PROGBITS,
            SHF_ALLOC | SHF_WRITE,
            0,
            data_off,
            spec.data.len() as u64,
            0,
            0,
            8,
            0,
        );
    }
    if rela_idx.is_some() {
        push_shdr(
            &mut buf,
            name_rela,
            SHT_RELA,
            0,
            0,
            rela_off,
            rela_text.len() as u64,
            symtab_idx as u32,
            shn_text as u32,
            8,
            24,
        );
    }
    push_shdr(
        &mut buf,
        name_gnu_stack,
        SHT_PROGBITS,
        0,
        0,
        shoff,
        0,
        0,
        0,
        1,
        0,
    );
    push_shdr(
        &mut buf,
        name_symtab,
        SHT_SYMTAB,
        0,
        0,
        symtab_off,
        symtab.len() as u64,
        strtab_idx as u32,
        first_global,
        8,
        24,
    );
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

    buf[0..4].copy_from_slice(&ELF_MAGIC);
    buf[4] = ELFCLASS64;
    buf[5] = ELFDATA2LSB;
    buf[6] = EV_CURRENT;
    buf[16..18].copy_from_slice(&ET_REL.to_le_bytes());
    buf[18..20].copy_from_slice(&EM_X86_64.to_le_bytes());
    buf[20..24].copy_from_slice(&(EV_CURRENT as u32).to_le_bytes());
    buf[40..48].copy_from_slice(&shoff.to_le_bytes());
    buf[52..54].copy_from_slice(&64u16.to_le_bytes());
    buf[58..60].copy_from_slice(&64u16.to_le_bytes());
    buf[60..62].copy_from_slice(&shnum.to_le_bytes());
    buf[62..64].copy_from_slice(&shstrtab_idx.to_le_bytes());

    buf
}

/// Independently validate a full ELF64 `ET_REL` object including W^X section
/// flags, `.symtab` local/global ordering, and `.rela.text` offset/symbol/type bounds.
pub fn validate_elf64_rel_full(bytes: &[u8]) -> Result<(), ElfError> {
    validate_elf64_rel(bytes)?;
    let e_shoff = read_u64(bytes, 40) as usize;
    let e_shnum = read_u16(bytes, 60) as usize;

    let mut symtab_count: Option<usize> = None;
    let mut symtab_info: usize = 0;
    let mut symtab_off: usize = 0;
    for i in 0..e_shnum {
        let base = e_shoff + i * 64;
        let sh_type = read_u32(bytes, base + 4);
        let sh_flags = read_u64(bytes, base + 8);
        let sh_offset = read_u64(bytes, base + 24) as usize;
        let sh_size = read_u64(bytes, base + 32) as usize;
        let sh_info = read_u32(bytes, base + 44) as usize;
        if (sh_flags & SHF_WRITE) != 0 && (sh_flags & SHF_EXECINSTR) != 0 {
            return Err(ElfError::SectionOutOfBounds(i));
        }
        if sh_type == SHT_SYMTAB {
            if sh_size % 24 != 0 {
                return Err(ElfError::SectionOutOfBounds(i));
            }
            symtab_off = sh_offset;
            symtab_count = Some(sh_size / 24);
            symtab_info = sh_info;
        }
    }
    if let Some(count) = symtab_count {
        if symtab_info > count {
            return Err(ElfError::BadHeaderSizes);
        }
        for si in 0..count {
            let st_info = bytes[symtab_off + si * 24 + 4];
            let bind = st_info >> 4;
            if si < symtab_info && bind != STB_LOCAL {
                return Err(ElfError::BadHeaderSizes);
            }
            if si >= symtab_info && bind == STB_LOCAL {
                return Err(ElfError::BadHeaderSizes);
            }
        }
    }
    for i in 0..e_shnum {
        let base = e_shoff + i * 64;
        let sh_type = read_u32(bytes, base + 4);
        if sh_type != SHT_RELA {
            continue;
        }
        let sh_offset = read_u64(bytes, base + 24) as usize;
        let sh_size = read_u64(bytes, base + 32) as usize;
        let target_idx = read_u32(bytes, base + 44) as usize;
        if sh_size % 24 != 0 || target_idx >= e_shnum {
            return Err(ElfError::SectionOutOfBounds(i));
        }
        let target_base = e_shoff + target_idx * 64;
        let target_size = read_u64(bytes, target_base + 32);
        let n_rel = sh_size / 24;
        let sym_max = symtab_count.unwrap_or(0) as u64;
        for ri in 0..n_rel {
            let r_off = read_u64(bytes, sh_offset + ri * 24);
            let r_info = read_u64(bytes, sh_offset + ri * 24 + 8);
            let r_sym = r_info >> 32;
            let r_type = (r_info & 0xFFFF_FFFF) as u32;
            if r_off.checked_add(4).map_or(true, |e| e > target_size) {
                return Err(ElfError::SectionOutOfBounds(i));
            }
            if r_sym >= sym_max || (r_type != R_X86_64_PC32 && r_type != R_X86_64_PLT32) {
                return Err(ElfError::BadHeaderSizes);
            }
        }
    }
    Ok(())
}
