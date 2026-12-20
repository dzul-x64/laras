#!/usr/bin/env python3
"""Generate R02 capability matrix and epoch-versioned bootstrap whitelist."""
from __future__ import annotations

import json
import sys
from pathlib import Path


def main() -> int:
    repo = Path(__file__).resolve().parents[1]
    out_dir = repo / "evidence/r00_r12"
    out_dir.mkdir(parents=True, exist_ok=True)

    cap_matrix = {
        "schema": "hova.r02.capability_matrix.1",
        "scope": "M14-M20 baseline64 + IDDE 01-11 reconciliation",
        "pipeline_stages": ["source", "typecheck", "evaluator", "SIR", "MIR", "ABI", "ELF", "proof"],
        "capabilities": [
            {
                "id": "baseline64_int_arith_checked_u8",
                "status": "IMPLEMENTED_AND_BOUNDED_PROVED",
                "stages": {
                    "source": "ok", "typecheck": "ok", "evaluator": "ok",
                    "SIR": "ok", "MIR": "ok", "ABI": "ok", "ELF": "ok",
                    "proof": "connected_semantic_preservation_checkedAddU8 (65536 u8x8 pairs)"
                },
                "note": "Checked add u8 proved across all 65,536 (u8,u8) pairs with bound CERT_VERSION 3."
            },
            {
                "id": "baseline64_int_arith_wrapping",
                "status": "IMPLEMENTED_TESTED",
                "stages": {
                    "source": "ok", "typecheck": "ok", "evaluator": "ok",
                    "SIR": "ok", "MIR": "ok", "ABI": "ok", "ELF": "ok",
                    "proof": "UNPROVEN_GENERAL"
                },
                "note": "Tested across 393,216 8-bit ordered pairs in Rust + 104 native matrix."
            },
            {
                "id": "baseline64_branches_and_loops",
                "status": "IMPLEMENTED_TESTED",
                "stages": {
                    "source": "ok", "typecheck": "ok", "evaluator": "ok",
                    "SIR": "ok", "MIR": "ok", "ABI": "ok", "ELF": "ok",
                    "proof": "BOUNDED_WITNESS_ONLY"
                },
                "note": "AdmittedProg witnesses only; general semantic preservation UNPROVEN."
            },
            {
                "id": "baseline64_sysv_abi_calls_0_7_args",
                "status": "IMPLEMENTED_TESTED",
                "stages": {
                    "source": "ok", "typecheck": "ok", "evaluator": "ok",
                    "SIR": "ok", "MIR": "ok", "ABI": "ok", "ELF": "ok",
                    "proof": "UNPROVEN_GENERAL"
                },
                "note": "6 register args + stack arg tested; full ABI/spill formal theorem UNPROVEN."
            },
            {
                "id": "baseline64_regalloc_spill",
                "status": "IMPLEMENTED_TESTED",
                "stages": {
                    "source": "ok", "typecheck": "ok", "evaluator": "ok",
                    "SIR": "ok", "MIR": "ok", "ABI": "ok", "ELF": "ok",
                    "proof": "UNPROVEN_GENERAL"
                },
                "note": "Spill slots > 3 scratch slots explicitly disclosed as UNPROVEN."
            },
            {
                "id": "mir_opt_fold_copy",
                "status": "IMPLEMENTED_PROOF_PINNED",
                "stages": {
                    "source": "n/a", "typecheck": "n/a", "evaluator": "n/a",
                    "SIR": "n/a", "MIR": "ok", "ABI": "n/a", "ELF": "ok",
                    "proof": "formal/proof_root.sha256 (Opt/Proofs.olean, Opt/MirOpt.olean, opt_check)"
                },
                "note": "Enforced fail-closed rc=4 in both hova build --opt and hova report (R07)."
            },
            {
                "id": "elf64_exec_validation_4096_congruence",
                "status": "IMPLEMENTED_RUST_LEAN_ALIGNED",
                "stages": {
                    "source": "n/a", "typecheck": "n/a", "evaluator": "n/a",
                    "SIR": "n/a", "MIR": "n/a", "ABI": "n/a", "ELF": "ok",
                    "proof": "formal/Link/ElfExec.lean + Proofs.lean (13/13 axioms)"
                },
                "note": "p_offset % 4096 == p_vaddr % 4096 enforced independently of p_align."
            },
            {
                "id": "explicit_negative_type_and_control",
                "status": "IMPLEMENTED_REJECTED",
                "stages": {
                    "source": "reject", "typecheck": "reject", "evaluator": "n/a",
                    "SIR": "n/a", "MIR": "n/a", "ABI": "n/a", "ELF": "none",
                    "proof": "n/a"
                },
                "note": "7 negative corpus cases (wrong type, non-bool cond, uninit use, join uninit, bad target, break outside loop, unapproved target)."
            },
            {
                "id": "deferred_relaxedWeakMemory",
                "status": "DEFERRED_DENIED",
                "stages": {"source": "deny rc=3", "typecheck": "deny rc=3", "ELF": "none"},
                "note": "Strictly denied on all public routes."
            },
            {
                "id": "deferred_riscv64Target",
                "status": "DEFERRED_DENIED",
                "stages": {"source": "deny rc=3", "typecheck": "deny rc=3", "ELF": "none"},
                "note": "Strictly denied on all public routes."
            },
            {
                "id": "deferred_aarch64Target",
                "status": "DEFERRED_DENIED",
                "stages": {"source": "deny rc=3", "typecheck": "deny rc=3", "ELF": "none"},
                "note": "Strictly denied on all public routes."
            },
            {
                "id": "deferred_avx512",
                "status": "DEFERRED_DENIED",
                "stages": {"source": "deny rc=3", "typecheck": "deny rc=3", "ELF": "none"},
                "note": "Strictly denied on all public routes."
            },
            {
                "id": "full_idde_contracts_vcgen_selfhost",
                "status": "UNPROVEN_FUTURE_TARGET",
                "stages": {"source": "partial/absent", "proof": "UNPROVEN"},
                "note": "Covered by R05, R06, R10, R11, R12; never silently dropped."
            },
        ],
    }

    req = json.loads((repo / "R00-R12/contract/requirements.json").read_text(encoding="utf-8"))
    subset_items = []
    for j in range(1, 19):
        k = f"3.{j}"
        subset_items.append({
            "id": k,
            "requirement": req[k]["requirement"],
            "bootstrap_status": "WHITELISTED_TARGET_EPOCH_0",
            "removes_full_language_obligation": False,
        })

    whitelist = {
        "schema": "hova.r02.bootstrap_whitelist.1",
        "epoch": "bootstrap-epoch-0",
        "policy": "A bootstrap exclusion NEVER removes a full-language obligation.",
        "source_range": "IDDE 3.1-3.18",
        "denied_deferred_features": ["avx512", "aarch64Target", "riscv64Target", "relaxedWeakMemory"],
        "allowed_target": "baseline64",
        "items": subset_items,
    }

    (out_dir / "r02_capability_matrix.json").write_text(json.dumps(cap_matrix, indent=2) + "\n", encoding="utf-8")
    (out_dir / "r02_bootstrap_whitelist.json").write_text(json.dumps(whitelist, indent=2) + "\n", encoding="utf-8")
    print(f"R02 generated: r02_capability_matrix.json ({len(cap_matrix['capabilities'])} rows), r02_bootstrap_whitelist.json ({len(subset_items)} items)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
