//! M00 host prototype: no_std core for the frozen u8 contract.
//!
//! This crate contains the independent widened-integer oracle, the candidate
//! source evaluator, the x86-64 byte emitter, a narrow decoder, a machine
//! interpreter, a byte validator, and the negative-control helpers.  It has no
//! external dependencies and no allocator.
#![no_std]

pub const MAX_BYTES: usize = 12;
pub const MAX_INSTRS: usize = 6;

// ---------------------------------------------------------------------------
// Outcomes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    CheckedAdd,
    WrappingAdd,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trap {
    Overflow,
}

/// Terminal observation.  The variant is the tag; the payload is read only
/// after the tag, exactly as the contract requires.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Value(u8),
    Trap(Trap),
}

impl Outcome {
    pub fn tag(self) -> u8 {
        match self {
            Outcome::Value(_) => 0,
            Outcome::Trap(_) => 1,
        }
    }

    pub fn payload(self) -> u8 {
        match self {
            Outcome::Value(v) => v,
            Outcome::Trap(_) => 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Oracle and candidate evaluator
// ---------------------------------------------------------------------------

/// Independent oracle: widened integer addition, explicit range comparison
/// and explicit remainder.  It never calls the candidate evaluator.
pub fn oracle(op: Op, a: u8, b: u8) -> Outcome {
    let sum: u16 = (a as u16) + (b as u16);
    match op {
        Op::CheckedAdd => {
            if sum < 256 {
                Outcome::Value(sum as u8)
            } else {
                Outcome::Trap(Trap::Overflow)
            }
        }
        Op::WrappingAdd => Outcome::Value((sum % 256) as u8),
    }
}

/// Candidate source evaluator, written with the host integer operations.
pub fn source_eval(op: Op, a: u8, b: u8) -> Outcome {
    match op {
        Op::CheckedAdd => match a.checked_add(b) {
            Some(v) => Outcome::Value(v),
            None => Outcome::Trap(Trap::Overflow),
        },
        Op::WrappingAdd => Outcome::Value(a.wrapping_add(b)),
    }
}

// ---------------------------------------------------------------------------
// Byte buffer, emitter and decoder
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Bytes {
    buf: [u8; MAX_BYTES],
    len: usize,
}

impl Bytes {
    pub fn new() -> Self {
        Bytes {
            buf: [0; MAX_BYTES],
            len: 0,
        }
    }

    pub fn push(&mut self, b: u8) {
        self.buf[self.len] = b;
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for Bytes {
    fn default() -> Self {
        Self::new()
    }
}

/// Real x86-64 encodings for the supported forms.  The checked sequence is
/// add/`jb` to a designated `int3` trap marker; the wrapping sequence is add
/// followed by `ret`.
pub fn emit(op: Op, a: u8, b: u8) -> Bytes {
    let mut out = Bytes::new();
    out.push(0xB0);
    out.push(a);
    out.push(0xB3);
    out.push(b);
    out.push(0x00);
    out.push(0xD8);
    match op {
        Op::CheckedAdd => {
            out.push(0x72);
            out.push(0x01);
            out.push(0xC3);
            out.push(0xCC);
        }
        Op::WrappingAdd => {
            out.push(0xC3);
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Instr {
    MovAl(u8),
    MovBl(u8),
    AddAlBl,
    Jc(u8),
    Ret,
    Trap,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Decoded {
    pub offset: usize,
    pub instr: Instr,
    pub len: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeError {
    Truncated,
    BadOpcode,
    TooManyInstructions,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DecodedProgram {
    items: [Option<Decoded>; MAX_INSTRS],
    len: usize,
}

impl DecodedProgram {
    pub fn get(&self, i: usize) -> Option<Decoded> {
        if i < self.len {
            self.items[i]
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

fn decode_one(bs: &[u8]) -> Result<(Instr, usize), DecodeError> {
    match bs {
        [] => Err(DecodeError::Truncated),
        [0xB0, v, ..] => Ok((Instr::MovAl(*v), 2)),
        [0xB3, v, ..] => Ok((Instr::MovBl(*v), 2)),
        [0x00, 0xD8, ..] => Ok((Instr::AddAlBl, 2)),
        [0x72, rel, ..] => Ok((Instr::Jc(*rel), 2)),
        [0xC3, ..] => Ok((Instr::Ret, 1)),
        [0xCC, ..] => Ok((Instr::Trap, 1)),
        [0xB0, ..] | [0xB3, ..] | [0x00, ..] | [0x72, ..] => Err(DecodeError::Truncated),
        _ => Err(DecodeError::BadOpcode),
    }
}

/// Narrow decoder.  Any unsupported byte rejects; trailing bytes are decoded
/// as further instructions and later rejected by the validator.
pub fn decode(bytes: &[u8]) -> Result<DecodedProgram, DecodeError> {
    let mut out = DecodedProgram {
        items: [None; MAX_INSTRS],
        len: 0,
    };
    let mut off = 0usize;
    while off < bytes.len() {
        if out.len == MAX_INSTRS {
            return Err(DecodeError::TooManyInstructions);
        }
        let (instr, len) = decode_one(&bytes[off..])?;
        out.items[out.len] = Some(Decoded { offset: off, instr, len });
        out.len += 1;
        off += len;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Machine
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MachineError {
    PcOutOfRange,
    BadTarget,
    StepLimit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Flags {
    pub cf: bool,
    pub of: bool,
}

/// Independent architectural flags for 8-bit addition: unsigned carry (`cf`)
/// and signed two's-complement overflow (`of`).
pub fn compute_add_flags(a: u8, b: u8) -> Flags {
    let sum = (a as u16) + (b as u16);
    Flags {
        cf: sum >= 256,
        of: (a as i8).checked_add(b as i8).is_none(),
    }
}

/// Check straight-line flag discipline: `jc` requires a live defined flag, and
/// a second `add` while the prior flag is still unconsumed is rejected.
pub fn flag_discipline_ok(prog: &DecodedProgram) -> bool {
    let mut live = false;
    for i in 0..prog.len() {
        let Some(d) = prog.get(i) else {
            return false;
        };
        match d.instr {
            Instr::AddAlBl => {
                if live {
                    return false;
                }
                live = true;
            }
            Instr::Jc(_) => {
                if !live {
                    return false;
                }
                live = false;
            }
            _ => {}
        }
    }
    true
}

fn find_at_offset(prog: &DecodedProgram, off: usize) -> Option<Decoded> {
    for i in 0..prog.len() {
        if let Some(d) = prog.get(i) {
            if d.offset == off {
                return Some(d);
            }
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CarryMode {
    Unsigned,
    Signed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BranchPolicy {
    Carry,
    Never,
    NotCarry,
}

#[derive(Clone, Copy)]
pub struct MachineConfig {
    pub carry: CarryMode,
    pub branch: BranchPolicy,
}

pub const REAL_MACHINE: MachineConfig = MachineConfig {
    carry: CarryMode::Unsigned,
    branch: BranchPolicy::Carry,
};

/// Execute a decoded program using byte-offset PC and signed `rel8` branch
/// displacement.  The observation tag is produced by the terminal instruction
/// reached, not by the payload.  Absent fetches return `PcOutOfRange`, and
/// backwards/interior/out-of-bounds branch targets return `BadTarget`.
pub fn execute(prog: &DecodedProgram, cfg: MachineConfig) -> Result<Outcome, MachineError> {
    let mut al: u8 = 0;
    let mut bl: u8 = 0;
    let mut flags = Flags {
        cf: false,
        of: false,
    };
    let mut pc = 0usize;
    let mut steps = 0usize;
    loop {
        if steps > 16 {
            return Err(MachineError::StepLimit);
        }
        steps += 1;
        let d = find_at_offset(prog, pc).ok_or(MachineError::PcOutOfRange)?;
        match d.instr {
            Instr::MovAl(v) => {
                al = v;
                pc = d.offset + d.len;
            }
            Instr::MovBl(v) => {
                bl = v;
                pc = d.offset + d.len;
            }
            Instr::AddAlBl => {
                let sum = (al as u16) + (bl as u16);
                flags = compute_add_flags(al, bl);
                al = (sum % 256) as u8;
                pc = d.offset + d.len;
            }
            Instr::Jc(rel) => {
                let cond = match cfg.carry {
                    CarryMode::Unsigned => flags.cf,
                    CarryMode::Signed => flags.of,
                };
                let take = match cfg.branch {
                    BranchPolicy::Carry => cond,
                    BranchPolicy::Never => false,
                    BranchPolicy::NotCarry => !cond,
                };
                if take {
                    let disp = rel as i8;
                    if disp < 0 {
                        return Err(MachineError::BadTarget);
                    }
                    let target = d.offset + d.len + disp as usize;
                    if find_at_offset(prog, target).is_none() {
                        return Err(MachineError::BadTarget);
                    }
                    pc = target;
                } else {
                    pc = d.offset + d.len;
                }
            }
            Instr::Ret => return Ok(Outcome::Value(al)),
            Instr::Trap => return Ok(Outcome::Trap(Trap::Overflow)),
        }
    }
}

// ---------------------------------------------------------------------------
// Validator
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reject {
    Decode(DecodeError),
    WrongProgram,
    FlagClobber,
    MissingBranch,
    UnexpectedBranch,
    MissingTrap,
    BranchTarget,
}

pub fn intent_len(op: Op) -> usize {
    match op {
        Op::CheckedAdd => 6,
        Op::WrappingAdd => 4,
    }
}

pub fn intent_instr(op: Op, a: u8, b: u8, i: usize) -> Instr {
    match op {
        Op::CheckedAdd => match i {
            0 => Instr::MovAl(a),
            1 => Instr::MovBl(b),
            2 => Instr::AddAlBl,
            3 => Instr::Jc(1),
            4 => Instr::Ret,
            _ => Instr::Trap,
        },
        Op::WrappingAdd => match i {
            0 => Instr::MovAl(a),
            1 => Instr::MovBl(b),
            2 => Instr::AddAlBl,
            _ => Instr::Ret,
        },
    }
}

fn find_jc(prog: &DecodedProgram) -> Option<Decoded> {
    for i in 0..prog.len() {
        if let Some(d) = prog.get(i) {
            if matches!(d.instr, Instr::Jc(_)) {
                return Some(d);
            }
        }
    }
    None
}

fn find_trap(prog: &DecodedProgram) -> Option<Decoded> {
    for i in 0..prog.len() {
        if let Some(d) = prog.get(i) {
            if matches!(d.instr, Instr::Trap) {
                return Some(d);
            }
        }
    }
    None
}

/// Validate exact bytes against the intent.  Acceptance requires the decoded
/// instruction list to equal the intent, flag discipline to hold, and control
/// transfer to land cleanly on the intended trap instruction boundary.
pub fn validate_bytes(op: Op, a: u8, b: u8, bytes: &[u8]) -> Result<DecodedProgram, Reject> {
    let prog = decode(bytes).map_err(Reject::Decode)?;
    if prog.len() != intent_len(op) {
        return Err(Reject::WrongProgram);
    }
    for i in 0..prog.len() {
        let d = prog.get(i).ok_or(Reject::WrongProgram)?;
        if d.instr != intent_instr(op, a, b, i) {
            return Err(Reject::WrongProgram);
        }
    }
    if !flag_discipline_ok(&prog) {
        return Err(Reject::FlagClobber);
    }
    match op {
        Op::WrappingAdd => {
            if find_jc(&prog).is_some() {
                Err(Reject::UnexpectedBranch)
            } else {
                Ok(prog)
            }
        }
        Op::CheckedAdd => {
            let j = find_jc(&prog).ok_or(Reject::MissingBranch)?;
            let t = find_trap(&prog).ok_or(Reject::MissingTrap)?;
            match j.instr {
                Instr::Jc(rel) => {
                    let disp = rel as i8;
                    if disp < 0 {
                        return Err(Reject::BranchTarget);
                    }
                    let target = j.offset + j.len + disp as usize;
                    if target == t.offset && find_at_offset(&prog, target) == Some(t) {
                        Ok(prog)
                    } else {
                        Err(Reject::BranchTarget)
                    }
                }
                _ => Err(Reject::MissingBranch),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Register views and constrained assignment
// ---------------------------------------------------------------------------

/// One 64-bit register as eight bytes, little-endian.
#[derive(Clone, Copy)]
pub struct ByteReg {
    pub bytes: [u8; 8],
}

impl ByteReg {
    pub fn new() -> Self {
        ByteReg { bytes: [0; 8] }
    }

    pub fn read(&self, i: usize) -> u8 {
        self.bytes[i]
    }

    /// Byte-granular write: only the named byte changes.
    pub fn write(&mut self, i: usize, v: u8) {
        self.bytes[i] = v;
    }

    /// 32-bit write: low four bytes replaced and the upper four zeroed.
    pub fn write_eax(&mut self, v: u32) {
        self.bytes[..4].copy_from_slice(&v.to_le_bytes());
        self.bytes[4..].fill(0);
    }
}

impl Default for ByteReg {
    fn default() -> Self {
        Self::new()
    }
}

/// A valid (AH/AL) assignment preserves the live value across the write; an
/// overlapping (AL/AL) assignment loses it.
pub fn assignment_preserves(valid: bool) -> bool {
    let mut r = ByteReg::new();
    if valid {
        r.write(1, 0xAA);
        r.write(0, 0x11);
        r.read(1) == 0xAA
    } else {
        r.write(0, 0xAA);
        r.write(0, 0x11);
        r.read(0) == 0xAA
    }
}

/// An EAX write overlaps AH: the live value in byte 1 is not preserved.
pub fn eax_preserves_ah() -> bool {
    let mut r = ByteReg::new();
    r.write(1, 0xAA);
    r.write_eax(0x1122_3344);
    r.read(1) == 0xAA
}

// ---------------------------------------------------------------------------
// Comparators, coverage and evidence
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mismatch {
    pub expected: Outcome,
    pub observed: Outcome,
}

pub fn compare(expected: Outcome, observed: Outcome) -> Result<(), Mismatch> {
    if expected.tag() != observed.tag() {
        return Err(Mismatch { expected, observed });
    }
    match (expected, observed) {
        (Outcome::Value(e), Outcome::Value(o)) if e == o => Ok(()),
        (Outcome::Trap(e), Outcome::Trap(o)) if e == o => Ok(()),
        _ => Err(Mismatch { expected, observed }),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CoverageError {
    Missing(u16),
    Duplicate(u16),
}

/// Every pair ID for one operation must occur exactly once.
pub fn check_coverage(ids: &[u16]) -> Result<(), CoverageError> {
    let mut seen = [false; 65536];
    for id in ids {
        let i = *id as usize;
        if seen[i] {
            return Err(CoverageError::Duplicate(*id));
        }
        seen[i] = true;
    }
    for (i, s) in seen.iter().enumerate() {
        if !s {
            return Err(CoverageError::Missing(i as u16));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct EvidenceRecord {
    pub id: u32,
    pub digest: [u8; 32],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EvidenceError {
    Missing(u32),
    Stale(u32),
    Unexpected(u32),
}

/// Reconcile expected evidence identities against the produced ones.
pub fn check_evidence(
    expected: &[EvidenceRecord],
    actual: &[EvidenceRecord],
) -> Result<(), EvidenceError> {
    for e in expected {
        match actual.iter().find(|x| x.id == e.id) {
            None => return Err(EvidenceError::Missing(e.id)),
            Some(x) if x.digest != e.digest => return Err(EvidenceError::Stale(e.id)),
            Some(_) => {}
        }
    }
    for x in actual {
        if !expected.iter().any(|e| e.id == x.id) {
            return Err(EvidenceError::Unexpected(x.id));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// SHA-256 (NIST FIPS 180-4), used for evidence identity
// ---------------------------------------------------------------------------

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let mut a = h[0];
    let mut b = h[1];
    let mut c = h[2];
    let mut d = h[3];
    let mut e = h[4];
    let mut f = h[5];
    let mut g = h[6];
    let mut hh = h[7];
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let t1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(hh);
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut block = [0u8; 64];
    let full = data.len() / 64;
    for i in 0..full {
        block.copy_from_slice(&data[i * 64..(i + 1) * 64]);
        compress(&mut h, &block);
    }
    let rem = data.len() % 64;
    let mut tail = [0u8; 128];
    tail[..rem].copy_from_slice(&data[full * 64..]);
    tail[rem] = 0x80;
    let total = if rem < 56 { 64 } else { 128 };
    let bits = (data.len() as u64) * 8;
    tail[total - 8..total].copy_from_slice(&bits.to_be_bytes());
    for j in 0..total / 64 {
        block.copy_from_slice(&tail[j * 64..(j + 1) * 64]);
        compress(&mut h, &block);
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

/// Lowercase hexadecimal rendering into a caller-provided buffer.
pub fn hex(out: &mut [u8; 64], digest: &[u8; 32]) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    for (i, b) in digest.iter().enumerate() {
        out[i * 2] = DIGITS[(b >> 4) as usize];
        out[i * 2 + 1] = DIGITS[(b & 0xF) as usize];
    }
}

/// Render bytes as hexadecimal into the caller buffer; returns the used
/// prefix length or `None` when the buffer is too small.
pub fn hex_bytes<'a>(out: &'a mut [u8], bytes: &[u8]) -> Option<&'a [u8]> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    if out.len() < bytes.len() * 2 {
        return None;
    }
    for (i, b) in bytes.iter().enumerate() {
        out[i * 2] = DIGITS[(b >> 4) as usize];
        out[i * 2 + 1] = DIGITS[(b & 0xF) as usize];
    }
    Some(&out[..bytes.len() * 2])
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha_vectors() {
        assert_eq!(
            sha256(b""),
            [
                0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f,
                0xb9, 0x24, 0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b,
                0x78, 0x52, 0xb8, 0x55
            ]
        );
    }

    #[test]
    fn oracle_boundaries() {
        assert_eq!(oracle(Op::CheckedAdd, 0, 0), Outcome::Value(0));
        assert_eq!(oracle(Op::CheckedAdd, 255, 0), Outcome::Value(255));
        assert_eq!(oracle(Op::CheckedAdd, 255, 1), Outcome::Trap(Trap::Overflow));
        assert_eq!(oracle(Op::WrappingAdd, 255, 1), Outcome::Value(0));
        assert_eq!(oracle(Op::WrappingAdd, 250, 10), Outcome::Value(4));
    }

    #[test]
    fn emitted_bytes_validate() {
        for a in [0u8, 1, 127, 200, 255] {
            for b in [0u8, 1, 55, 128, 255] {
                for op in [Op::CheckedAdd, Op::WrappingAdd] {
                    let bytes = emit(op, a, b);
                    let prog = validate_bytes(op, a, b, bytes.as_slice()).expect("accept");
                    let observed = execute(&prog, REAL_MACHINE).expect("halts");
                    assert_eq!(observed, oracle(op, a, b));
                }
            }
        }
    }

    #[test]
    fn swapped_artifact_rejected() {
        let bytes = emit(Op::CheckedAdd, 3, 4);
        assert_eq!(
            validate_bytes(Op::WrappingAdd, 3, 4, bytes.as_slice()),
            Err(Reject::WrongProgram)
        );
    }

    #[test]
    fn distinct_cf_and_of_flags() {
        assert_eq!(
            compute_add_flags(127, 1),
            Flags {
                cf: false,
                of: true
            }
        );
        assert_eq!(
            compute_add_flags(255, 1),
            Flags {
                cf: true,
                of: false
            }
        );
        assert_eq!(
            compute_add_flags(0, 0),
            Flags {
                cf: false,
                of: false
            }
        );
    }

    #[test]
    fn backwards_and_interior_branches_rejected() {
        // jc 0xFE (-2 signed) must fault with BadTarget, never Trap::Overflow.
        let back = [0xB0, 255, 0xB3, 1, 0x00, 0xD8, 0x72, 0xFE, 0xC3, 0xCC];
        let back_prog = decode(&back).expect("decodes");
        assert_eq!(execute(&back_prog, REAL_MACHINE), Err(MachineError::BadTarget));

        // Mixed-size sequence where jc 1 lands mid-instruction inside mov al, 99.
        let interior = [0xB0, 255, 0xB3, 1, 0x00, 0xD8, 0x72, 0x01, 0xB0, 99, 0xCC];
        let interior_prog = decode(&interior).expect("decodes");
        assert_eq!(
            execute(&interior_prog, REAL_MACHINE),
            Err(MachineError::BadTarget)
        );

        // Empty program fails with PcOutOfRange, never Trap::Overflow.
        let empty_prog = decode(&[]).expect("decodes");
        assert_eq!(
            execute(&empty_prog, REAL_MACHINE),
            Err(MachineError::PcOutOfRange)
        );
    }
}
