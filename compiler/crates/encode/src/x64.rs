use alloc::vec;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum X64Instr {
    Nop,
    Ret,
    Ud2,
    Int3,
    Add8RR { dst: u8, src: u8 },
    Add64RR { dst: u8, src: u8 },
    Mov64Imm32 { dst: u8, imm: i64 },
    JmpRel8(i64),
    JcRel8(i64),
    JoRel8(i64),
    JmpRel32(i64),
    JeRel32(i64),
    MovAlImm8(u8),
    MovClImm8(u8),
    MovzxEdiAl,
    Syscall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    Rel8OutOfRange(i64),
    Rel32OutOfRange(i64),
    Imm32OutOfRange(i64),
    InvalidRegister(u8),
}

#[inline]
pub fn is_int8(x: i64) -> bool {
    (-128..=127).contains(&x)
}

#[inline]
pub fn is_int32(x: i64) -> bool {
    (-2147483648..=2147483647).contains(&x)
}

#[inline]
fn encode_int8(x: i64) -> u8 {
    x as i8 as u8
}

#[inline]
fn decode_int8(b: u8) -> i64 {
    b as i8 as i64
}

#[inline]
fn encode_int32_le(x: i64) -> [u8; 4] {
    (x as i32).to_le_bytes()
}

#[inline]
fn decode_int32_le(b0: u8, b1: u8, b2: u8, b3: u8) -> i64 {
    i32::from_le_bytes([b0, b1, b2, b3]) as i64
}

#[inline]
fn modrm_reg_reg(reg: u8, rm: u8) -> u8 {
    0xC0 + ((reg & 7) << 3) + (rm & 7)
}

#[inline]
fn rex_w(reg: u8, rm: u8) -> u8 {
    let r_bit = if reg >= 8 { 4 } else { 0 };
    let b_bit = if rm >= 8 { 1 } else { 0 };
    0x48 + r_bit + b_bit
}

pub fn encode_one(ins: X64Instr) -> Result<Vec<u8>, EncodeError> {
    match ins {
        X64Instr::Nop => Ok(vec![0x90]),
        X64Instr::Ret => Ok(vec![0xC3]),
        X64Instr::Ud2 => Ok(vec![0x0F, 0x0B]),
        X64Instr::Int3 => Ok(vec![0xCC]),
        X64Instr::Add8RR { dst, src } => {
            if dst >= 4 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 4 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![0x00, modrm_reg_reg(src, dst)])
        }
        X64Instr::Add64RR { dst, src } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 16 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![rex_w(src, dst), 0x01, modrm_reg_reg(src, dst)])
        }
        X64Instr::Mov64Imm32 { dst, imm } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if !is_int32(imm) {
                return Err(EncodeError::Imm32OutOfRange(imm));
            }
            let le = encode_int32_le(imm);
            Ok(vec![rex_w(0, dst), 0xC7, modrm_reg_reg(0, dst), le[0], le[1], le[2], le[3]])
        }
        X64Instr::JmpRel8(d) => {
            if !is_int8(d) {
                return Err(EncodeError::Rel8OutOfRange(d));
            }
            Ok(vec![0xEB, encode_int8(d)])
        }
        X64Instr::JcRel8(d) => {
            if !is_int8(d) {
                return Err(EncodeError::Rel8OutOfRange(d));
            }
            Ok(vec![0x72, encode_int8(d)])
        }
        X64Instr::JoRel8(d) => {
            if !is_int8(d) {
                return Err(EncodeError::Rel8OutOfRange(d));
            }
            Ok(vec![0x70, encode_int8(d)])
        }
        X64Instr::JmpRel32(d) => {
            if !is_int32(d) {
                return Err(EncodeError::Rel32OutOfRange(d));
            }
            let le = encode_int32_le(d);
            Ok(vec![0xE9, le[0], le[1], le[2], le[3]])
        }
        X64Instr::JeRel32(d) => {
            if !is_int32(d) {
                return Err(EncodeError::Rel32OutOfRange(d));
            }
            let le = encode_int32_le(d);
            Ok(vec![0x0F, 0x84, le[0], le[1], le[2], le[3]])
        }
        X64Instr::MovAlImm8(imm) => Ok(vec![0xB0, imm]),
        X64Instr::MovClImm8(imm) => Ok(vec![0xB1, imm]),
        X64Instr::MovzxEdiAl => Ok(vec![0x0F, 0xB6, 0xF8]),
        X64Instr::Syscall => Ok(vec![0x0F, 0x05]),
    }
}

pub fn decode_one(bytes: &[u8]) -> Option<(X64Instr, &[u8])> {
    match bytes {
        [0x90, rest @ ..] => Some((X64Instr::Nop, rest)),
        [0xC3, rest @ ..] => Some((X64Instr::Ret, rest)),
        [0xCC, rest @ ..] => Some((X64Instr::Int3, rest)),
        [0x0F, 0x0B, rest @ ..] => Some((X64Instr::Ud2, rest)),
        [0xB0, imm, rest @ ..] => Some((X64Instr::MovAlImm8(*imm), rest)),
        [0xB1, imm, rest @ ..] => Some((X64Instr::MovClImm8(*imm), rest)),
        [0x0F, 0xB6, 0xF8, rest @ ..] => Some((X64Instr::MovzxEdiAl, rest)),
        [0x0F, 0x05, rest @ ..] => Some((X64Instr::Syscall, rest)),
        [0x00, m, rest @ ..] if *m >= 0xC0 => {
            let reg = (m - 0xC0) / 8;
            let rm = (m - 0xC0) % 8;
            if rm < 4 && reg < 4 {
                Some((X64Instr::Add8RR { dst: rm, src: reg }, rest))
            } else {
                None
            }
        }
        [0xEB, d, rest @ ..] => Some((X64Instr::JmpRel8(decode_int8(*d)), rest)),
        [0x72, d, rest @ ..] => Some((X64Instr::JcRel8(decode_int8(*d)), rest)),
        [0x70, d, rest @ ..] => Some((X64Instr::JoRel8(decode_int8(*d)), rest)),
        [0xE9, b0, b1, b2, b3, rest @ ..] => {
            Some((X64Instr::JmpRel32(decode_int32_le(*b0, *b1, *b2, *b3)), rest))
        }
        [0x0F, 0x84, b0, b1, b2, b3, rest @ ..] => {
            Some((X64Instr::JeRel32(decode_int32_le(*b0, *b1, *b2, *b3)), rest))
        }
        [rex, 0x01, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::Add64RR { dst: rm, src: reg }, rest))
            } else {
                None
            }
        }
        [rex, 0xC7, m, b0, b1, b2, b3, rest @ ..]
            if (*rex == 0x48 || *rex == 0x49) && *m >= 0xC0 && *m < 0xC8 =>
        {
            let b_bit = if *rex == 0x49 { 8 } else { 0 };
            let rm = b_bit + (m - 0xC0);
            Some((
                X64Instr::Mov64Imm32 {
                    dst: rm,
                    imm: decode_int32_le(*b0, *b1, *b2, *b3),
                },
                rest,
            ))
        }
        _ => None,
    }
}

pub fn encode_seq(instrs: &[X64Instr]) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::new();
    for &ins in instrs {
        out.extend_from_slice(&encode_one(ins)?);
    }
    Ok(out)
}

pub fn decode_seq(mut bytes: &[u8]) -> Option<Vec<X64Instr>> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let (ins, rest) = decode_one(bytes)?;
        out.push(ins);
        bytes = rest;
    }
    Some(out)
}
