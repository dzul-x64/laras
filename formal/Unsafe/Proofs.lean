import Unsafe.Profile

namespace UnsafeCheck

theorem pure_op_ok :
    validateOp ⟨"add", .pure, false, false, [.pure], .ring3User⟩ = .ok () := rfl

theorem raw_mem_in_safe_rejected :
    validateOp ⟨"load_raw", .memRaw, false, true, [.memRaw], .ring3User⟩ =
      .error (.missingUnsafeBlock "load_raw") := rfl

theorem raw_mem_unproved_rejected :
    validateOp ⟨"load_raw", .memRaw, true, false, [.memRaw], .ring3User⟩ =
      .error (.unprovedPrecondition "load_raw") := rfl

theorem priv_hw_in_ring3_rejected :
    validateOp ⟨"cli", .privHw, true, true, [.privHw], .ring3User⟩ =
      .error (.privilegeDenied "cli") := rfl

theorem priv_hw_in_ring0_static_ok :
    validateOp ⟨"cli", .privHw, true, true, [.privHw], .ring0Kernel⟩ = .ok () := rfl

theorem undeclared_effect_rejected :
    validateOp ⟨"write_raw", .memRaw, true, true, [.pure], .ring3User⟩ =
      .error (.undeclaredEffect "write_raw") := rfl

end UnsafeCheck
