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
    Sub8RR { dst: u8, src: u8 },
    Sub64RR { dst: u8, src: u8 },
    Imul64RR { dst: u8, src: u8 },
    Mov64RR { dst: u8, src: u8 },
    Mov64Imm32 { dst: u8, imm: i64 },
    Mov64Imm64 { dst: u8, imm: i64 },
    Cmp8RR { lhs: u8, rhs: u8 },
    Cmp64RR { lhs: u8, rhs: u8 },
    Test64RR { a: u8, b: u8 },
    Xor64RR { dst: u8, src: u8 },
    And64RR { dst: u8, src: u8 },
    Or64RR { dst: u8, src: u8 },
    Not64R { dst: u8 },
    Shl64RaxCl,
    Shr64RaxCl,
    Sar64RaxCl,
    SetccAl(u8),
    Movzx64Al,
    Movsx64Al,
    Movzx64Ax,
    Movsx64Ax,
    Mov32Eax,
    Movsxd64Eax,
    Add16AxCx,
    Sub16AxCx,
    Add32EaxEcx,
    Sub32EaxEcx,
    Mul8Cl,
    Imul8Cl,
    Mul16Cx,
    Imul16Cx,
    Mul32Ecx,
    Imul32Ecx,
    Mul64Rcx,
    Imul64Rcx,
    Cqo,
    Div64Rcx,
    Idiv64Rcx,
    Clc,
    Stc,
    PushRbp,
    PopRbp,
    MovRbpRsp,
    MovRspRbp,
    SubRspImm32(i64),
    AddRspImm32(i64),
    LoadRbpDisp32 { dst: u8, disp: i64 },
    StoreRbpDisp32 { src: u8, disp: i64 },
    LeaRbpDisp32 { dst: u8, disp: i64 },
    LeaRipRel32 { dst: u8, disp: i32 },
    LoadMem8 { dst: u8, base: u8, disp: i64 },
    LoadMem8S { dst: u8, base: u8, disp: i64 },
    LoadMem16 { dst: u8, base: u8, disp: i64 },
    LoadMem16S { dst: u8, base: u8, disp: i64 },
    LoadMem32 { dst: u8, base: u8, disp: i64 },
    LoadMem32S { dst: u8, base: u8, disp: i64 },
    LoadMem64 { dst: u8, base: u8, disp: i64 },
    StoreMem8 { base: u8, disp: i64, src: u8 },
    StoreMem16 { base: u8, disp: i64, src: u8 },
    StoreMem32 { base: u8, disp: i64, src: u8 },
    StoreMem64 { base: u8, disp: i64, src: u8 },
    JmpRel8(i64),
    JcRel8(i64),
    JoRel8(i64),
    JmpRel32(i64),
    JeRel32(i64),
    JccRel32 { cc: u8, disp: i64 },
    CallRel32(i64),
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

#[inline]
fn rex_opt(reg: u8, rm: u8, force: bool) -> Option<u8> {
    let r_bit = if reg >= 8 { 4 } else { 0 };
    let b_bit = if rm >= 8 { 1 } else { 0 };
    let bits = r_bit + b_bit;
    if bits != 0 || force {
        Some(0x40 + bits)
    } else {
        None
    }
}

fn push_mem_disp32(out: &mut Vec<u8>, reg: u8, base: u8, disp: i64) -> Result<(), EncodeError> {
    if reg >= 16 {
        return Err(EncodeError::InvalidRegister(reg));
    }
    if base >= 16 {
        return Err(EncodeError::InvalidRegister(base));
    }
    if !is_int32(disp) {
        return Err(EncodeError::Imm32OutOfRange(disp));
    }
    let modrm = 0x80 | ((reg & 7) << 3) | (base & 7);
    out.push(modrm);
    if (base & 7) == 4 {
        out.push(0x24);
    }
    let le = encode_int32_le(disp);
    out.extend_from_slice(&le);
    Ok(())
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
        X64Instr::Sub8RR { dst, src } => {
            if dst >= 4 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 4 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![0x28, modrm_reg_reg(src, dst)])
        }
        X64Instr::Sub64RR { dst, src } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 16 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![rex_w(src, dst), 0x29, modrm_reg_reg(src, dst)])
        }
        X64Instr::Imul64RR { dst, src } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 16 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![rex_w(dst, src), 0x0F, 0xAF, modrm_reg_reg(dst, src)])
        }
        X64Instr::Mov64RR { dst, src } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 16 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![rex_w(src, dst), 0x89, modrm_reg_reg(src, dst)])
        }
        X64Instr::Mov64Imm64 { dst, imm } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            let le = imm.to_le_bytes();
            let mut v = vec![rex_w(0, dst), 0xB8 + (dst & 7)];
            v.extend_from_slice(&le);
            Ok(v)
        }
        X64Instr::Cmp8RR { lhs, rhs } => {
            if lhs >= 4 {
                return Err(EncodeError::InvalidRegister(lhs));
            }
            if rhs >= 4 {
                return Err(EncodeError::InvalidRegister(rhs));
            }
            Ok(vec![0x38, modrm_reg_reg(rhs, lhs)])
        }
        X64Instr::Cmp64RR { lhs, rhs } => {
            if lhs >= 16 {
                return Err(EncodeError::InvalidRegister(lhs));
            }
            if rhs >= 16 {
                return Err(EncodeError::InvalidRegister(rhs));
            }
            Ok(vec![rex_w(rhs, lhs), 0x39, modrm_reg_reg(rhs, lhs)])
        }
        X64Instr::Test64RR { a, b } => {
            if a >= 16 {
                return Err(EncodeError::InvalidRegister(a));
            }
            if b >= 16 {
                return Err(EncodeError::InvalidRegister(b));
            }
            Ok(vec![rex_w(b, a), 0x85, modrm_reg_reg(b, a)])
        }
        X64Instr::Xor64RR { dst, src } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 16 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![rex_w(src, dst), 0x31, modrm_reg_reg(src, dst)])
        }
        X64Instr::And64RR { dst, src } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 16 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![rex_w(src, dst), 0x21, modrm_reg_reg(src, dst)])
        }
        X64Instr::Or64RR { dst, src } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if src >= 16 {
                return Err(EncodeError::InvalidRegister(src));
            }
            Ok(vec![rex_w(src, dst), 0x09, modrm_reg_reg(src, dst)])
        }
        X64Instr::Not64R { dst } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            Ok(vec![rex_w(0, dst), 0xF7, modrm_reg_reg(2, dst)])
        }
        X64Instr::Shl64RaxCl => Ok(vec![0x48, 0xD3, 0xE0]),
        X64Instr::Shr64RaxCl => Ok(vec![0x48, 0xD3, 0xE8]),
        X64Instr::Sar64RaxCl => Ok(vec![0x48, 0xD3, 0xF8]),
        X64Instr::SetccAl(cc) => Ok(vec![0x0F, 0x90 + (cc & 0x0F), 0xC0]),
        X64Instr::Movzx64Al => Ok(vec![0x48, 0x0F, 0xB6, 0xC0]),
        X64Instr::PushRbp => Ok(vec![0x55]),
        X64Instr::PopRbp => Ok(vec![0x5D]),
        X64Instr::MovRbpRsp => Ok(vec![0x48, 0x89, 0xE5]),
        X64Instr::MovRspRbp => Ok(vec![0x48, 0x89, 0xEC]),
        X64Instr::SubRspImm32(d) => {
            if !is_int32(d) {
                return Err(EncodeError::Imm32OutOfRange(d));
            }
            let le = encode_int32_le(d);
            Ok(vec![0x48, 0x81, 0xEC, le[0], le[1], le[2], le[3]])
        }
        X64Instr::AddRspImm32(d) => {
            if !is_int32(d) {
                return Err(EncodeError::Imm32OutOfRange(d));
            }
            let le = encode_int32_le(d);
            Ok(vec![0x48, 0x81, 0xC4, le[0], le[1], le[2], le[3]])
        }
        X64Instr::LoadRbpDisp32 { dst, disp } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if !is_int32(disp) {
                return Err(EncodeError::Imm32OutOfRange(disp));
            }
            let le = encode_int32_le(disp);
            let modrm = 0x80 + ((dst & 7) << 3) + 5;
            Ok(vec![rex_w(dst, 5), 0x8B, modrm, le[0], le[1], le[2], le[3]])
        }
        X64Instr::StoreRbpDisp32 { src, disp } => {
            if src >= 16 {
                return Err(EncodeError::InvalidRegister(src));
            }
            if !is_int32(disp) {
                return Err(EncodeError::Imm32OutOfRange(disp));
            }
            let le = encode_int32_le(disp);
            let modrm = 0x80 + ((src & 7) << 3) + 5;
            Ok(vec![rex_w(src, 5), 0x89, modrm, le[0], le[1], le[2], le[3]])
        }
        X64Instr::LeaRbpDisp32 { dst, disp } => {
            if dst >= 16 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            if !is_int32(disp) {
                return Err(EncodeError::Imm32OutOfRange(disp));
            }
            let le = encode_int32_le(disp);
            let modrm = 0x80 + ((dst & 7) << 3) + 5;
            Ok(vec![rex_w(dst, 5), 0x8D, modrm, le[0], le[1], le[2], le[3]])
        }
        X64Instr::LoadMem8 { dst, base, disp } => {
            let mut out = vec![rex_w(dst, base), 0x0F, 0xB6];
            push_mem_disp32(&mut out, dst, base, disp)?;
            Ok(out)
        }
        X64Instr::LoadMem8S { dst, base, disp } => {
            let mut out = vec![rex_w(dst, base), 0x0F, 0xBE];
            push_mem_disp32(&mut out, dst, base, disp)?;
            Ok(out)
        }
        X64Instr::LoadMem16 { dst, base, disp } => {
            let mut out = vec![rex_w(dst, base), 0x0F, 0xB7];
            push_mem_disp32(&mut out, dst, base, disp)?;
            Ok(out)
        }
        X64Instr::LoadMem16S { dst, base, disp } => {
            let mut out = vec![rex_w(dst, base), 0x0F, 0xBF];
            push_mem_disp32(&mut out, dst, base, disp)?;
            Ok(out)
        }
        X64Instr::LoadMem32 { dst, base, disp } => {
            let mut out = Vec::new();
            if let Some(r) = rex_opt(dst, base, false) {
                out.push(r);
            }
            out.push(0x8B);
            push_mem_disp32(&mut out, dst, base, disp)?;
            Ok(out)
        }
        X64Instr::LoadMem32S { dst, base, disp } => {
            let mut out = vec![rex_w(dst, base), 0x63];
            push_mem_disp32(&mut out, dst, base, disp)?;
            Ok(out)
        }
        X64Instr::LoadMem64 { dst, base, disp } => {
            let mut out = vec![rex_w(dst, base), 0x8B];
            push_mem_disp32(&mut out, dst, base, disp)?;
            Ok(out)
        }
        X64Instr::StoreMem8 { base, disp, src } => {
            let mut out = Vec::new();
            if let Some(r) = rex_opt(src, base, src >= 4) {
                out.push(r);
            }
            out.push(0x88);
            push_mem_disp32(&mut out, src, base, disp)?;
            Ok(out)
        }
        X64Instr::StoreMem16 { base, disp, src } => {
            let mut out = vec![0x66];
            if let Some(r) = rex_opt(src, base, false) {
                out.push(r);
            }
            out.push(0x89);
            push_mem_disp32(&mut out, src, base, disp)?;
            Ok(out)
        }
        X64Instr::StoreMem32 { base, disp, src } => {
            let mut out = Vec::new();
            if let Some(r) = rex_opt(src, base, false) {
                out.push(r);
            }
            out.push(0x89);
            push_mem_disp32(&mut out, src, base, disp)?;
            Ok(out)
        }
        X64Instr::StoreMem64 { base, disp, src } => {
            let mut out = vec![rex_w(src, base), 0x89];
            push_mem_disp32(&mut out, src, base, disp)?;
            Ok(out)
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
        X64Instr::JccRel32 { cc, disp } => {
            if !is_int32(disp) {
                return Err(EncodeError::Rel32OutOfRange(disp));
            }
            let le = encode_int32_le(disp);
            Ok(vec![0x0F, 0x80 + (cc & 0x0F), le[0], le[1], le[2], le[3]])
        }
        X64Instr::LeaRipRel32 { dst, disp } => {
            if dst > 15 {
                return Err(EncodeError::InvalidRegister(dst));
            }
            let rex = 0x48 | if dst >= 8 { 0x04 } else { 0x00 };
            let modrm = ((dst & 7) << 3) | 0x05;
            let le = disp.to_le_bytes();
            Ok(vec![rex, 0x8D, modrm, le[0], le[1], le[2], le[3]])
        }
        X64Instr::CallRel32(d) => {
            if !is_int32(d) {
                return Err(EncodeError::Rel32OutOfRange(d));
            }
            let le = encode_int32_le(d);
            Ok(vec![0xE8, le[0], le[1], le[2], le[3]])
        }
        X64Instr::MovAlImm8(imm) => Ok(vec![0xB0, imm]),
        X64Instr::MovClImm8(imm) => Ok(vec![0xB1, imm]),
        X64Instr::MovzxEdiAl => Ok(vec![0x0F, 0xB6, 0xF8]),
        X64Instr::Syscall => Ok(vec![0x0F, 0x05]),
        X64Instr::Movsx64Al => Ok(vec![0x48, 0x0F, 0xBE, 0xC0]),
        X64Instr::Movzx64Ax => Ok(vec![0x48, 0x0F, 0xB7, 0xC0]),
        X64Instr::Movsx64Ax => Ok(vec![0x48, 0x0F, 0xBF, 0xC0]),
        X64Instr::Mov32Eax => Ok(vec![0x89, 0xC0]),
        X64Instr::Movsxd64Eax => Ok(vec![0x48, 0x63, 0xC0]),
        X64Instr::Add16AxCx => Ok(vec![0x66, 0x01, 0xC8]),
        X64Instr::Sub16AxCx => Ok(vec![0x66, 0x29, 0xC8]),
        X64Instr::Add32EaxEcx => Ok(vec![0x01, 0xC8]),
        X64Instr::Sub32EaxEcx => Ok(vec![0x29, 0xC8]),
        X64Instr::Mul8Cl => Ok(vec![0xF6, 0xE1]),
        X64Instr::Imul8Cl => Ok(vec![0xF6, 0xE9]),
        X64Instr::Mul16Cx => Ok(vec![0x66, 0xF7, 0xE1]),
        X64Instr::Imul16Cx => Ok(vec![0x66, 0xF7, 0xE9]),
        X64Instr::Mul32Ecx => Ok(vec![0xF7, 0xE1]),
        X64Instr::Imul32Ecx => Ok(vec![0xF7, 0xE9]),
        X64Instr::Mul64Rcx => Ok(vec![0x48, 0xF7, 0xE1]),
        X64Instr::Imul64Rcx => Ok(vec![0x48, 0xF7, 0xE9]),
        X64Instr::Cqo => Ok(vec![0x48, 0x99]),
        X64Instr::Div64Rcx => Ok(vec![0x48, 0xF7, 0xF1]),
        X64Instr::Idiv64Rcx => Ok(vec![0x48, 0xF7, 0xF9]),
        X64Instr::Clc => Ok(vec![0xF8]),
        X64Instr::Stc => Ok(vec![0xF9]),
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
        [0x55, rest @ ..] => Some((X64Instr::PushRbp, rest)),
        [0x5D, rest @ ..] => Some((X64Instr::PopRbp, rest)),
        [0x48, 0x89, 0xE5, rest @ ..] => Some((X64Instr::MovRbpRsp, rest)),
        [0x48, 0x89, 0xEC, rest @ ..] => Some((X64Instr::MovRspRbp, rest)),
        [0x48, 0x0F, 0xB6, 0xC0, rest @ ..] => Some((X64Instr::Movzx64Al, rest)),
        [0x48, 0x0F, 0xBE, 0xC0, rest @ ..] => Some((X64Instr::Movsx64Al, rest)),
        [0x48, 0x0F, 0xB7, 0xC0, rest @ ..] => Some((X64Instr::Movzx64Ax, rest)),
        [0x48, 0x0F, 0xBF, 0xC0, rest @ ..] => Some((X64Instr::Movsx64Ax, rest)),
        [0x89, 0xC0, rest @ ..] => Some((X64Instr::Mov32Eax, rest)),
        [0x48, 0x63, 0xC0, rest @ ..] => Some((X64Instr::Movsxd64Eax, rest)),
        [0x66, 0x01, 0xC8, rest @ ..] => Some((X64Instr::Add16AxCx, rest)),
        [0x66, 0x29, 0xC8, rest @ ..] => Some((X64Instr::Sub16AxCx, rest)),
        [0x01, 0xC8, rest @ ..] => Some((X64Instr::Add32EaxEcx, rest)),
        [0x29, 0xC8, rest @ ..] => Some((X64Instr::Sub32EaxEcx, rest)),
        [0xF6, 0xE1, rest @ ..] => Some((X64Instr::Mul8Cl, rest)),
        [0xF6, 0xE9, rest @ ..] => Some((X64Instr::Imul8Cl, rest)),
        [0x66, 0xF7, 0xE1, rest @ ..] => Some((X64Instr::Mul16Cx, rest)),
        [0x66, 0xF7, 0xE9, rest @ ..] => Some((X64Instr::Imul16Cx, rest)),
        [0xF7, 0xE1, rest @ ..] => Some((X64Instr::Mul32Ecx, rest)),
        [0xF7, 0xE9, rest @ ..] => Some((X64Instr::Imul32Ecx, rest)),
        [0x48, 0xF7, 0xE1, rest @ ..] => Some((X64Instr::Mul64Rcx, rest)),
        [0x48, 0xF7, 0xE9, rest @ ..] => Some((X64Instr::Imul64Rcx, rest)),
        [0x48, 0x99, rest @ ..] => Some((X64Instr::Cqo, rest)),
        [0x48, 0xF7, 0xF1, rest @ ..] => Some((X64Instr::Div64Rcx, rest)),
        [0x48, 0xF7, 0xF9, rest @ ..] => Some((X64Instr::Idiv64Rcx, rest)),
        [0xF8, rest @ ..] => Some((X64Instr::Clc, rest)),
        [0xF9, rest @ ..] => Some((X64Instr::Stc, rest)),
        [0x0F, op, 0xC0, rest @ ..] if (0x90..=0x9F).contains(op) => {
            Some((X64Instr::SetccAl(op - 0x90), rest))
        }
        [0x48, 0x81, 0xEC, b0, b1, b2, b3, rest @ ..] => {
            Some((X64Instr::SubRspImm32(decode_int32_le(*b0, *b1, *b2, *b3)), rest))
        }
        [0x48, 0x81, 0xC4, b0, b1, b2, b3, rest @ ..] => {
            Some((X64Instr::AddRspImm32(decode_int32_le(*b0, *b1, *b2, *b3)), rest))
        }
        [0xE8, b0, b1, b2, b3, rest @ ..] => {
            Some((X64Instr::CallRel32(decode_int32_le(*b0, *b1, *b2, *b3)), rest))
        }
        [0x28, m, rest @ ..] if *m >= 0xC0 => {
            let reg = (m - 0xC0) / 8;
            let rm = (m - 0xC0) % 8;
            if rm < 4 && reg < 4 {
                Some((X64Instr::Sub8RR { dst: rm, src: reg }, rest))
            } else {
                None
            }
        }
        [0x38, m, rest @ ..] if *m >= 0xC0 => {
            let reg = (m - 0xC0) / 8;
            let rm = (m - 0xC0) % 8;
            if rm < 4 && reg < 4 {
                Some((X64Instr::Cmp8RR { lhs: rm, rhs: reg }, rest))
            } else {
                None
            }
        }
        [0x00, m, rest @ ..] if *m >= 0xC0 => {
            let reg = (m - 0xC0) / 8;
            let rm = (m - 0xC0) % 8;
            if rm < 4 && reg < 4 {
                Some((X64Instr::Add8RR { dst: rm, src: reg }, rest))
            } else {
                None
            }
        }
        [0x48, 0xD3, 0xE0, rest @ ..] => Some((X64Instr::Shl64RaxCl, rest)),
        [0x48, 0xD3, 0xE8, rest @ ..] => Some((X64Instr::Shr64RaxCl, rest)),
        [0x48, 0xD3, 0xF8, rest @ ..] => Some((X64Instr::Sar64RaxCl, rest)),
        [rex, 0xF7, m, rest @ ..]
            if (*rex == 0x48 || *rex == 0x49) && *m >= 0xD0 && *m <= 0xD7 =>
        {
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let dst = b_bit + (m - 0xD0);
            Some((X64Instr::Not64R { dst }, rest))
        }
        [rex, 0x21, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::And64RR { dst: rm, src: reg }, rest))
            } else {
                None
            }
        }
        [rex, 0x09, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::Or64RR { dst: rm, src: reg }, rest))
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
        [0x0F, op, b0, b1, b2, b3, rest @ ..] if (0x80..=0x8F).contains(op) => Some((
            X64Instr::JccRel32 {
                cc: op - 0x80,
                disp: decode_int32_le(*b0, *b1, *b2, *b3),
            },
            rest,
        )),
        [rex, 0xB8..=0xBF, b0, b1, b2, b3, b4, b5, b6, b7, rest @ ..]
            if *rex == 0x48 || *rex == 0x49 =>
        {
            let op = bytes[1];
            let b_bit = if *rex == 0x49 { 8 } else { 0 };
            let dst = b_bit + (op - 0xB8);
            let imm = i64::from_le_bytes([*b0, *b1, *b2, *b3, *b4, *b5, *b6, *b7]);
            Some((X64Instr::Mov64Imm64 { dst, imm }, rest))
        }
        [rex, 0x29, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::Sub64RR { dst: rm, src: reg }, rest))
            } else {
                None
            }
        }
        [rex, 0x89, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::Mov64RR { dst: rm, src: reg }, rest))
            } else {
                None
            }
        }
        [rex, 0x39, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::Cmp64RR { lhs: rm, rhs: reg }, rest))
            } else {
                None
            }
        }
        [rex, 0x85, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::Test64RR { a: rm, b: reg }, rest))
            } else {
                None
            }
        }
        [rex, 0x31, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::Xor64RR { dst: rm, src: reg }, rest))
            } else {
                None
            }
        }
        [rex, 0x0F, 0xAF, m, rest @ ..]
            if (0x48..=0x4D).contains(rex) && *rex != 0x4A && *rex != 0x4B && *m >= 0xC0 =>
        {
            let r_bit = if (*rex & 4) != 0 { 8 } else { 0 };
            let b_bit = if (*rex & 1) != 0 { 8 } else { 0 };
            let reg = r_bit + (m - 0xC0) / 8;
            let rm = b_bit + (m - 0xC0) % 8;
            if rm < 16 && reg < 16 {
                Some((X64Instr::Imul64RR { dst: reg, src: rm }, rest))
            } else {
                None
            }
        }
        [rex, 0x8B, m, b0, b1, b2, b3, rest @ ..]
            if (*rex == 0x48 || *rex == 0x4C) && (*m & 0xC7) == 0x85 =>
        {
            let r_bit = if *rex == 0x4C { 8 } else { 0 };
            let dst = r_bit + ((m >> 3) & 7);
            Some((
                X64Instr::LoadRbpDisp32 {
                    dst,
                    disp: decode_int32_le(*b0, *b1, *b2, *b3),
                },
                rest,
            ))
        }
        [rex, 0x89, m, b0, b1, b2, b3, rest @ ..]
            if (*rex == 0x48 || *rex == 0x4C) && (*m & 0xC7) == 0x85 =>
        {
            let r_bit = if *rex == 0x4C { 8 } else { 0 };
            let src = r_bit + ((m >> 3) & 7);
            Some((
                X64Instr::StoreRbpDisp32 {
                    src,
                    disp: decode_int32_le(*b0, *b1, *b2, *b3),
                },
                rest,
            ))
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
