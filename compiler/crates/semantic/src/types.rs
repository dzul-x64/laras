use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use laras_frontend::{BinOp, ScalarType};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolvedType {
    Scalar(ScalarType),
    Addr,
    Array(Box<ResolvedType>, u64),
    Struct(String),
    Ptr {
        is_mut: bool,
        inner: Box<ResolvedType>,
    },
    Slice {
        is_mut: bool,
        inner: Box<ResolvedType>,
    },
}

impl ResolvedType {
    pub fn as_scalar(&self) -> Option<ScalarType> {
        match self {
            Self::Scalar(s) => Some(*s),
            _ => None,
        }
    }

    pub fn is_ptr(&self) -> bool {
        matches!(self, Self::Ptr { .. })
    }

    pub fn is_slice(&self) -> bool {
        matches!(self, Self::Slice { .. })
    }

    pub fn is_borrow(&self) -> bool {
        matches!(self, Self::Ptr { .. } | Self::Slice { .. })
    }

    pub fn is_aggregate(&self) -> bool {
        matches!(self, Self::Array(_, _) | Self::Struct(_))
    }

    pub fn to_str_repr(&self) -> String {
        match self {
            Self::Scalar(s) => String::from(s.as_str()),
            Self::Addr => String::from("addr"),
            Self::Array(elem, n) => format!("[{}; {}]", elem.to_str_repr(), n),
            Self::Struct(name) => name.clone(),
            Self::Ptr {
                is_mut: false,
                inner,
            } => format!("ptr<{}>", inner.to_str_repr()),
            Self::Ptr {
                is_mut: true,
                inner,
            } => format!("ptr<mut {}>", inner.to_str_repr()),
            Self::Slice {
                is_mut: false,
                inner,
            } => format!("slice<{}>", inner.to_str_repr()),
            Self::Slice {
                is_mut: true,
                inner,
            } => format!("slice<mut {}>", inner.to_str_repr()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldLayout {
    pub name: String,
    pub ty: ResolvedType,
    pub offset: u64,
    pub size: u64,
    pub align: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructLayout {
    pub name: String,
    pub fields: Vec<FieldLayout>,
    pub size: u64,
    pub align: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeLayout {
    pub size: u64,
    pub align: u64,
}

pub fn checked_align_up(val: u64, align: u64) -> Option<u64> {
    if align <= 1 {
        return Some(val);
    }
    let rem = val % align;
    if rem == 0 {
        Some(val)
    } else {
        val.checked_add(align - rem)
    }
}

pub fn compute_layout(ty: &ResolvedType, structs: &[StructLayout]) -> Result<TypeLayout, &'static str> {
    match ty {
        ResolvedType::Scalar(ScalarType::I8 | ScalarType::U8 | ScalarType::Bool) => {
            Ok(TypeLayout { size: 1, align: 1 })
        }
        ResolvedType::Scalar(ScalarType::I16 | ScalarType::U16) => {
            Ok(TypeLayout { size: 2, align: 2 })
        }
        ResolvedType::Scalar(ScalarType::I32 | ScalarType::U32) => {
            Ok(TypeLayout { size: 4, align: 4 })
        }
        ResolvedType::Scalar(ScalarType::I64 | ScalarType::U64) => {
            Ok(TypeLayout { size: 8, align: 8 })
        }
        ResolvedType::Scalar(ScalarType::Void) => Ok(TypeLayout { size: 0, align: 1 }),
        ResolvedType::Addr | ResolvedType::Ptr { .. } => Ok(TypeLayout { size: 8, align: 8 }),
        ResolvedType::Slice { .. } => Ok(TypeLayout { size: 16, align: 8 }),
        ResolvedType::Array(elem, n) => {
            if *n == 0 {
                return Err("LENGTH");
            }
            let el = compute_layout(elem, structs)?;
            let stride = checked_align_up(el.size, el.align).ok_or("SIZE")?;
            let size = stride.checked_mul(*n).ok_or("SIZE")?;
            if size > i32::MAX as u64 {
                return Err("SIZE");
            }
            Ok(TypeLayout {
                size,
                align: el.align,
            })
        }
        ResolvedType::Struct(name) => {
            let s = structs
                .iter()
                .find(|s| s.name == *name)
                .ok_or("TYPE")?;
            Ok(TypeLayout {
                size: s.size,
                align: s.align,
            })
        }
    }
}

pub fn array_stride(elem: &ResolvedType, structs: &[StructLayout]) -> Result<u64, &'static str> {
    let el = compute_layout(elem, structs)?;
    checked_align_up(el.size, el.align).ok_or("SIZE")
}

pub fn is_int_type(ty: ScalarType) -> bool {
    !matches!(ty, ScalarType::Bool | ScalarType::Void)
}

pub fn is_signed(ty: ScalarType) -> bool {
    matches!(
        ty,
        ScalarType::I8 | ScalarType::I16 | ScalarType::I32 | ScalarType::I64
    )
}

pub fn bit_width(ty: ScalarType) -> u32 {
    match ty {
        ScalarType::I8 | ScalarType::U8 => 8,
        ScalarType::I16 | ScalarType::U16 => 16,
        ScalarType::I32 | ScalarType::U32 => 32,
        ScalarType::I64 | ScalarType::U64 => 64,
        ScalarType::Bool | ScalarType::Void => 0,
    }
}

pub fn min_val(ty: ScalarType) -> i128 {
    match ty {
        ScalarType::I8 => -128,
        ScalarType::I16 => -32_768,
        ScalarType::I32 => -2_147_483_648,
        ScalarType::I64 => -9_223_372_036_854_775_808,
        _ => 0,
    }
}

pub fn max_val(ty: ScalarType) -> i128 {
    match ty {
        ScalarType::I8 => 127,
        ScalarType::I16 => 32_767,
        ScalarType::I32 => 2_147_483_647,
        ScalarType::I64 => 9_223_372_036_854_775_807,
        ScalarType::U8 => 255,
        ScalarType::U16 => 65_535,
        ScalarType::U32 => 4_294_967_295,
        ScalarType::U64 => 18_446_744_073_709_551_615,
        _ => 0,
    }
}

pub fn in_range(ty: ScalarType, v: i128) -> bool {
    is_int_type(ty) && v >= min_val(ty) && v <= max_val(ty)
}

pub fn can_widen(src: ScalarType, dst: ScalarType) -> bool {
    if src == dst {
        return true;
    }
    is_int_type(src) && is_int_type(dst) && min_val(dst) <= min_val(src) && max_val(src) <= max_val(dst)
}

pub fn common_type(a: ScalarType, b: ScalarType) -> Option<ScalarType> {
    if !is_int_type(a) || !is_int_type(b) {
        return None;
    }
    if a == b {
        return Some(a);
    }
    if can_widen(a, b) {
        return Some(b);
    }
    if can_widen(b, a) {
        return Some(a);
    }
    for cand in [ScalarType::I16, ScalarType::I32, ScalarType::I64] {
        if can_widen(a, cand) && can_widen(b, cand) {
            return Some(cand);
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapReason {
    Overflow,
    DivByZero,
    ShiftOutOfRange,
    ConvOverflow,
    Bounds,
    Origin,
    FuelExhausted,
    ContractViolation,
}

impl TrapReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Overflow => "OVERFLOW",
            Self::DivByZero => "DIV_BY_ZERO",
            Self::ShiftOutOfRange => "SHIFT_OOB",
            Self::ConvOverflow => "CONV_OVERFLOW",
            Self::Bounds => "BOUNDS",
            Self::Origin => "ORIGIN",
            Self::FuelExhausted => "FUEL_EXHAUSTED",
            Self::ContractViolation => "CONTRACT_VIOLATION",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Val {
    Int(ScalarType, i128),
    Bool(bool),
    Void,
}

impl Val {
    pub fn to_out_str(self) -> String {
        match self {
            Self::Int(_, v) => format!("VAL {}", v),
            Self::Bool(true) => String::from("VAL true"),
            Self::Bool(false) => String::from("VAL false"),
            Self::Void => String::from("VAL void"),
        }
    }
}

pub fn wrap_int(ty: ScalarType, v: i128) -> i128 {
    let w = bit_width(ty);
    let m: i128 = 1i128 << w;
    let u = v.rem_euclid(m);
    if is_signed(ty) {
        let half: i128 = 1i128 << (w - 1);
        if u >= half {
            u - m
        } else {
            u
        }
    } else {
        u
    }
}

fn check_range(ty: ScalarType, v: i128) -> Result<Val, TrapReason> {
    if in_range(ty, v) {
        Ok(Val::Int(ty, v))
    } else {
        Err(TrapReason::Overflow)
    }
}

pub fn eval_checked_bin(ty: ScalarType, op: BinOp, a: i128, b: i128) -> Result<Val, TrapReason> {
    match op {
        BinOp::Add => a.checked_add(b).ok_or(TrapReason::Overflow).and_then(|v| check_range(ty, v)),
        BinOp::Sub => a.checked_sub(b).ok_or(TrapReason::Overflow).and_then(|v| check_range(ty, v)),
        BinOp::Mul => a.checked_mul(b).ok_or(TrapReason::Overflow).and_then(|v| check_range(ty, v)),
        BinOp::Div => {
            if b == 0 {
                return Err(TrapReason::DivByZero);
            }
            if is_signed(ty) && a == min_val(ty) && b == -1 {
                return Err(TrapReason::Overflow);
            }
            check_range(ty, a / b)
        }
        BinOp::Rem => {
            if b == 0 {
                return Err(TrapReason::DivByZero);
            }
            if is_signed(ty) && a == min_val(ty) && b == -1 {
                return Err(TrapReason::Overflow);
            }
            check_range(ty, a % b)
        }
        BinOp::BitAnd => {
            let ua = wrap_int(ScalarType::U64, a) as u64;
            let ub = wrap_int(ScalarType::U64, b) as u64;
            Ok(Val::Int(ty, wrap_int(ty, (ua & ub) as i128)))
        }
        BinOp::BitOr => {
            let ua = wrap_int(ScalarType::U64, a) as u64;
            let ub = wrap_int(ScalarType::U64, b) as u64;
            Ok(Val::Int(ty, wrap_int(ty, (ua | ub) as i128)))
        }
        BinOp::BitXor => {
            let ua = wrap_int(ScalarType::U64, a) as u64;
            let ub = wrap_int(ScalarType::U64, b) as u64;
            Ok(Val::Int(ty, wrap_int(ty, (ua ^ ub) as i128)))
        }
        BinOp::Eq => Ok(Val::Bool(a == b)),
        BinOp::Ne => Ok(Val::Bool(a != b)),
        BinOp::Lt => Ok(Val::Bool(a < b)),
        BinOp::Le => Ok(Val::Bool(a <= b)),
        BinOp::Gt => Ok(Val::Bool(a > b)),
        BinOp::Ge => Ok(Val::Bool(a >= b)),
        _ => Err(TrapReason::Overflow),
    }
}

pub fn eval_wrapping_bin(ty: ScalarType, name: &str, a: i128, b: i128) -> Result<Val, TrapReason> {
    let raw = match name {
        "add" => a.wrapping_add(b),
        "sub" => a.wrapping_sub(b),
        "mul" => a.wrapping_mul(b),
        _ => return Err(TrapReason::Overflow),
    };
    Ok(Val::Int(ty, wrap_int(ty, raw)))
}

pub fn eval_shift(ty: ScalarType, is_left: bool, a: i128, k: i128) -> Result<Val, TrapReason> {
    let w = bit_width(ty) as i128;
    if k < 0 || k >= w {
        return Err(TrapReason::ShiftOutOfRange);
    }
    let sh = k as u32;
    if is_left {
        let m: i128 = 1i128 << bit_width(ty);
        let u = a.rem_euclid(m) << sh;
        Ok(Val::Int(ty, wrap_int(ty, u)))
    } else if is_signed(ty) {
        Ok(Val::Int(ty, a >> sh))
    } else {
        Ok(Val::Int(ty, ((a as u64) >> sh) as i128))
    }
}

pub fn eval_cast(dst: ScalarType, v: Val) -> Result<Val, TrapReason> {
    match v {
        Val::Int(_, n) => {
            if is_int_type(dst) && in_range(dst, n) {
                Ok(Val::Int(dst, n))
            } else {
                Err(TrapReason::ConvOverflow)
            }
        }
        Val::Bool(b) => {
            if dst == ScalarType::Bool {
                Ok(Val::Bool(b))
            } else {
                Err(TrapReason::ConvOverflow)
            }
        }
        Val::Void => Err(TrapReason::ConvOverflow),
    }
}
