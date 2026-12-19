import Ext.Matrix

namespace Ext

theorem fp_authorized : requireAuthorized .fpF64CanonicalNan = true := rfl
theorem sse2_authorized : requireAuthorized .simdSse2Lane128 = true := rfl
theorem atomic_authorized : requireAuthorized .atomicAcqRel = true := rfl

theorem avx512_deferred : requireAuthorized .avx512 = false := rfl
theorem aarch64_deferred : requireAuthorized .aarch64Target = false := rfl
theorem riscv64_deferred : requireAuthorized .riscv64Target = false := rfl
theorem relaxed_deferred : requireAuthorized .relaxedWeakMemory = false := rfl

theorem sse2_f32x4_lane3_ok : checkSimdLane 4 3 = true := rfl
theorem sse2_f32x4_lane4_rejected : checkSimdLane 4 4 = false := rfl

theorem atomic_load_acquire_ok : checkAtomicLoadOrder .acquire = true := rfl
theorem atomic_load_release_rejected : checkAtomicLoadOrder .release = false := rfl
theorem atomic_store_release_ok : checkAtomicStoreOrder .release = true := rfl
theorem atomic_store_acquire_rejected : checkAtomicStoreOrder .acquire = false := rfl

end Ext
