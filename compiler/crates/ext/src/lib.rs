#![no_std]
extern crate alloc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtRow {
    FpF64CanonicalNan,
    SimdSse2Lane128,
    AtomicAcqRel,
    Avx512,
    Aarch64Target,
    Riscv64Target,
    RelaxedWeakMemory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemOrder {
    Relaxed,
    Acquire,
    Release,
    SeqCst,
}

pub const CANONICAL_QNAN_64: u64 = 0x7FF8_0000_0000_0000;

pub fn canonicalize_f64_bits(bits: u64) -> u64 {
    let exp = (bits >> 52) & 0x7FF;
    let frac = bits & 0x000F_FFFF_FFFF_FFFF;
    if exp == 0x7FF && frac != 0 {
        CANONICAL_QNAN_64
    } else {
        bits
    }
}

pub fn check_simd_lane(lane_count: usize, lane_idx: usize) -> bool {
    lane_idx < lane_count
}

pub fn check_atomic_load_order(order: MemOrder) -> bool {
    matches!(order, MemOrder::Acquire | MemOrder::SeqCst)
}

pub fn check_atomic_store_order(order: MemOrder) -> bool {
    matches!(order, MemOrder::Release | MemOrder::SeqCst)
}

pub fn require_authorized(row: ExtRow) -> bool {
    matches!(
        row,
        ExtRow::FpF64CanonicalNan | ExtRow::SimdSse2Lane128 | ExtRow::AtomicAcqRel
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_matrix_contracts_and_deferrals() {
        assert!(require_authorized(ExtRow::FpF64CanonicalNan));
        assert!(require_authorized(ExtRow::SimdSse2Lane128));
        assert!(require_authorized(ExtRow::AtomicAcqRel));
        assert!(!require_authorized(ExtRow::Avx512));
        assert!(!require_authorized(ExtRow::Aarch64Target));
        assert!(!require_authorized(ExtRow::Riscv64Target));
        assert!(!require_authorized(ExtRow::RelaxedWeakMemory));

        // Signaling NaN and alternate quiet NaN both canonicalize
        assert_eq!(canonicalize_f64_bits(0x7FF8_0000_0000_0001), CANONICAL_QNAN_64);
        assert_eq!(canonicalize_f64_bits(0xFFF0_0000_0000_0042), CANONICAL_QNAN_64);
        // +Infinity is preserved
        assert_eq!(canonicalize_f64_bits(0x7FF0_0000_0000_0000), 0x7FF0_0000_0000_0000);

        assert!(check_simd_lane(4, 3));
        assert!(!check_simd_lane(4, 4));
        assert!(check_atomic_load_order(MemOrder::Acquire));
        assert!(!check_atomic_load_order(MemOrder::Release));
        assert!(check_atomic_store_order(MemOrder::Release));
        assert!(!check_atomic_store_order(MemOrder::Acquire));
    }
}
