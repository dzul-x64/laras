use laras_frontend::ScalarType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsaFeature {
    Base64,
    Avx,
    Avx2,
    Bmi2,
}

impl IsaFeature {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Base64 => "base64",
            Self::Avx => "avx",
            Self::Avx2 => "avx2",
            Self::Bmi2 => "bmi2",
        }
    }
}

pub const BASELINE64: &[IsaFeature] = &[IsaFeature::Base64];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegWidth {
    W8,
    W16,
    W32,
    W64,
}

impl RegWidth {
    pub const fn bits(self) -> u32 {
        match self {
            Self::W8 => 8,
            Self::W16 => 16,
            Self::W32 => 32,
            Self::W64 => 64,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::W8 => "8",
            Self::W16 => "16",
            Self::W32 => "32",
            Self::W64 => "64",
        }
    }

    pub fn of_scalar(ty: ScalarType) -> Self {
        match ty {
            ScalarType::I8 | ScalarType::U8 | ScalarType::Bool => Self::W8,
            ScalarType::I16 | ScalarType::U16 => Self::W16,
            ScalarType::I32 | ScalarType::U32 => Self::W32,
            _ => Self::W64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysReg {
    Rax,
    Rbx,
    Rcx,
    Rdx,
    Rsi,
    Rdi,
    Rbp,
    Rsp,
    R8,
    R9,
    R10,
    R11,
    R12,
    R13,
    R14,
    R15,
}

impl PhysReg {
    pub const fn supports_high8(self) -> bool {
        matches!(self, Self::Rax | Self::Rbx | Self::Rcx | Self::Rdx)
    }

    pub const fn needs_rex(self) -> bool {
        matches!(
            self,
            Self::R8
                | Self::R9
                | Self::R10
                | Self::R11
                | Self::R12
                | Self::R13
                | Self::R14
                | Self::R15
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegView {
    Low8,
    High8,
    Low16,
    Low32,
    Full64,
}

impl RegView {
    pub const fn byte_mask(self) -> u8 {
        match self {
            Self::Low8 => 0x01,
            Self::High8 => 0x02,
            Self::Low16 => 0x03,
            Self::Low32 => 0x0F,
            Self::Full64 => 0xFF,
        }
    }
}

pub fn views_overlap(r1: PhysReg, v1: RegView, r2: PhysReg, v2: RegView) -> bool {
    r1 == r2 && (v1.byte_mask() & v2.byte_mask() != 0)
}

pub fn is_legal_view(r: PhysReg, v: RegView, has_rex: bool) -> bool {
    match v {
        RegView::High8 => r.supports_high8() && !has_rex,
        _ => true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CondCode {
    Carry,
    Overflow,
    Eq,
    Ne,
    LtS,
    LeS,
    GtS,
    GeS,
    LtU,
    LeU,
    GtU,
    GeU,
}

impl CondCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Carry => "c",
            Self::Overflow => "o",
            Self::Eq => "e",
            Self::Ne => "ne",
            Self::LtS => "l",
            Self::LeS => "le",
            Self::GtS => "g",
            Self::GeS => "ge",
            Self::LtU => "b",
            Self::LeU => "be",
            Self::GtU => "a",
            Self::GeU => "ae",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Flags {
    pub cf: bool,
    pub of: bool,
    pub zf: bool,
    pub sf: bool,
}

pub fn wrap_u(w: RegWidth, v: i128) -> i128 {
    let m: i128 = 1i128 << w.bits();
    v.rem_euclid(m)
}

pub fn wrap_s(w: RegWidth, v: i128) -> i128 {
    let m: i128 = 1i128 << w.bits();
    let half: i128 = 1i128 << (w.bits() - 1);
    let u = wrap_u(w, v);
    if u >= half {
        u - m
    } else {
        u
    }
}

pub fn eval_add_flags(w: RegWidth, a: i128, b: i128) -> (i128, Flags) {
    let ua = wrap_u(w, a);
    let ub = wrap_u(w, b);
    let m: i128 = 1i128 << w.bits();
    let half: i128 = 1i128 << (w.bits() - 1);
    let usum = ua + ub;
    let res_u = usum % m;
    let sa = if ua >= half { ua - m } else { ua };
    let sb = if ub >= half { ub - m } else { ub };
    let res_s = if res_u >= half { res_u - m } else { res_u };
    (
        res_u,
        Flags {
            cf: usum >= m,
            of: (sa >= 0 && sb >= 0 && res_s < 0) || (sa < 0 && sb < 0 && res_s >= 0),
            zf: res_u == 0,
            sf: res_u >= half,
        },
    )
}

pub fn eval_sub_flags(w: RegWidth, a: i128, b: i128) -> (i128, Flags) {
    let ua = wrap_u(w, a);
    let ub = wrap_u(w, b);
    let m: i128 = 1i128 << w.bits();
    let half: i128 = 1i128 << (w.bits() - 1);
    let res_u = (ua - ub).rem_euclid(m);
    let sa = if ua >= half { ua - m } else { ua };
    let sb = if ub >= half { ub - m } else { ub };
    let res_s = if res_u >= half { res_u - m } else { res_u };
    (
        res_u,
        Flags {
            cf: ua < ub,
            of: (sa >= 0 && sb < 0 && res_s < 0) || (sa < 0 && sb >= 0 && res_s >= 0),
            zf: res_u == 0,
            sf: res_u >= half,
        },
    )
}

pub fn eval_imul_flags(w: RegWidth, a: i128, b: i128, is_signed: bool) -> (i128, Flags) {
    let m: i128 = 1i128 << w.bits();
    let half: i128 = 1i128 << (w.bits() - 1);
    if is_signed {
        let sa = wrap_s(w, a);
        let sb = wrap_s(w, b);
        let prod = sa.checked_mul(sb);
        let res_u = wrap_u(w, sa.wrapping_mul(sb));
        let fits = matches!(prod, Some(p) if p >= -half && p < half);
        (
            res_u,
            Flags {
                cf: !fits,
                of: !fits,
                zf: res_u == 0,
                sf: res_u >= half,
            },
        )
    } else {
        let ua = wrap_u(w, a);
        let ub = wrap_u(w, b);
        let prod = ua.checked_mul(ub);
        let res_u = wrap_u(w, ua.wrapping_mul(ub));
        let fits = matches!(prod, Some(p) if p < m);
        (
            res_u,
            Flags {
                cf: !fits,
                of: !fits,
                zf: res_u == 0,
                sf: res_u >= half,
            },
        )
    }
}

pub fn eval_cond(cc: CondCode, fl: Flags) -> bool {
    match cc {
        CondCode::Carry => fl.cf,
        CondCode::Overflow => fl.of,
        CondCode::Eq => fl.zf,
        CondCode::Ne => !fl.zf,
        CondCode::LtS => fl.sf != fl.of,
        CondCode::LeS => fl.zf || (fl.sf != fl.of),
        CondCode::GtS => !fl.zf && (fl.sf == fl.of),
        CondCode::GeS => fl.sf == fl.of,
        CondCode::LtU => fl.cf,
        CondCode::LeU => fl.cf || fl.zf,
        CondCode::GtU => !fl.cf && !fl.zf,
        CondCode::GeU => !fl.cf,
    }
}
