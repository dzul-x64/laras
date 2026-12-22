# M14–M21 Independent Acceptance Corpus Manifest (Helium Medium)

Frozen acceptance corpus authored independently from `LARAS_M14-M21_Neon_Medium_Helium_Medium.md` Section 3 prior to M14–M21 implementation.
All 20 `.laras` files (13 positive, 7 negative) parse cleanly under `./compiler/target/release/laras check-syntax`.

- **Positive fixtures:** 13 (`positive/`)
- **Negative fixtures:** 7 (`negative/`)
- **Expected-results table:** `expected.json` (45 positive evaluation cases, 7 negative controls)
- **Held-out seeds:** `20261219` (`positive/09_heldout_seed_20261219.laras`), `9410567` (`positive/10_heldout_seed_9410567.laras`)

## Observation Protocol

1. **Full-width result observation:** Do not infer value equality from process exit status alone for values > 255 or signed integers. Observe full-width return values through the test harness (register/memory/stdout capture).
2. **Exit 132 vs `SIGILL`:** Returning `u8` value `132` terminates normally (`WIFEXITED`, `exit_code = 132`, `signal = null`). A `SIGILL` crash (signal `4`) is reported by shells as `128 + 4 = 132`. Always inspect raw wait status (`WIFEXITED` vs `WIFSIGNALED`) and declared trap-site PC.
3. **Trap vs fault:** Checked arithmetic traps (`TRAP OVERFLOW`) must match the declared trap kind and trap site. An unrelated `SIGILL`, segfault, harness crash, or fuel exhaustion is a test failure, never a source trap.
4. **M00 differential baseline preserved:** 65,536 pairs per operation, 32,896 checked values, 32,640 checked traps, 0 wrapping traps. Native sample coverage must be reported separately from exhaustive differential counts.
5. **ABI & resource limits:** `seven_arg` tests the first System V AMD64 stack argument (either accurate stack-arg lowering or explicit `UNSUPPORTED_ABI` rejection; never silent truncation). `high_pressure` tests register pressure and `--no-spill` enforcement.
6. **Deferred feature denials:** `negative/07_unapproved_target_note.laras` is valid syntax carrying policy-denial metadata for `riscv64Target`, `aarch64Target`, `relaxedWeakMemory`, `avx512`, and unknown `bogusFeature`. Must be rejected at the policy/target boundary before emitting artifacts.

## Syntax Constraints Observed

- Logical short-circuit operators use keywords `and`, `or`, `not` (not `&&`, `||`, `!`).
- Wrapping arithmetic uses qualified calls `wrapping.add(a, b)`.
- Declarations use `:=` (immutable by default, `mut` for mutable); assignments use `=`; uninitialized declarations use `name: Type`.
- Blocks use colon headers and strict 4-space indentation.
- Bare labels use `label:` and jumps use `jump label`.

## Positive Fixtures (`positive/`)

| File | Coverage | SHA-256 |
|---|---|---|
| `positive/01_arith_u8_checked.laras` | `u8` checked add (`0+0`, `127+1`, `255+0`, `255+1 -> TRAP OVERFLOW`) | `65329916420bd1b8cd5a6536d21fd048a075c35c0a7e99312e3b4944024ebb4e` |
| `positive/02_arith_u8_wrapping.laras` | `u8` wrapping add (`0+0`, `127+1`, `255+0`, `255+1 -> 0`, zero traps) | `d547db231ca472af897a9837cf28490dfe6192e243d284b44f214f49a28304ec` |
| `positive/03_arith_full_width.laras` | Full-width `i64`/`u64` (`1000+234=1234`, `200+200=400`) and normal `exit_132_val() -> 132` | `2c877cd480a2306d66b4ac7611dece55d1927429a0fb8e28f20a1e74eef449cc` |
| `positive/04_flags_signed_vs_unsigned.laras` | Signed `i8` (`127+1` overflow, `-128+-1` overflow) vs unsigned `u8` (`127+1=128`) | `ec6174c4ee7f54a2418b6e141d6d9bb183cf9fee32eff7aea5231e58933f7439` |
| `positive/05_branches_and_flag_clobber.laras` | Both `if`/`else` arms and intervening `wrapping.add` flag-clobber mutation | `af4eaeee9b1aaa582895ac01f2d472be8d0df949f61fd0ffd17cfcdebfc05dbe` |
| `positive/06_loop_sum_and_empty.laras` | Sum `1..=10 -> 55`, empty range `5..=4 -> 0`, `break` and `continue` | `33ca97f0b085c68964cab227a0b5efedceb62c049bfbc3068ade155437754539` |
| `positive/07_short_circuit_effects.laras` | Short-circuit `and`/`or` skipping trapping `u8` overflow operand | `f73d15cbba2255142f28a00015499800e2d7f8089702b00ed3cc83de512561c5` |
| `positive/08_independence_expr_and_inputs.laras` | Changed expr/same inputs, changed inputs/same code, renamed ids, varied CF shape | `92a67a24857a2a9b0aa9544655ab265f0aefc603078dbeff1aabf0292c23505e` |
| `positive/09_heldout_seed_20261219.laras` | Held-out well-typed fixture (seed `20261219`) | `75afffca044882e942172c18537997a14d151d80eaff073e0f3737dab29710cf` |
| `positive/10_heldout_seed_9410567.laras` | Held-out well-typed loop fixture (seed `9410567`) | `72a86cd7f912be33dba5f05771b91b6da0dee68707aef3c43259f35669c97fa1` |
| `positive/11_abi_args_0_6_and_live.laras` | 0-arg fn, 6-arg fn (last SysV reg arg), live value across call | `3f7ff860ba9d9c0e787985ea78c158219de762d9059b1f85d1d210fedb971d9e` |
| `positive/12_abi_seven_arg_stack.laras` | 7-arg fn (first SysV stack arg; accept accurate handling or explicit `UNSUPPORTED_ABI` reject) | `3fb179659944e85ad8286c4843c77f070ca10b40dfd5a8a0ecd9a9f0413965cb` |
| `positive/13_high_reg_pressure.laras` | High register-pressure live set for `--no-spill` and allocator testing | `7ef4ab239950a80fba7c3e84a8b8b01dcaf14cbe81c6fe336d2094d989bc168f` |

## Negative Fixtures (`negative/`)

| File | Expected Failure Class | SHA-256 |
|---|---|---|
| `negative/01_wrong_type_add.laras` | `SEM_TYPE_MISMATCH` (`i64 + u64`) | `bd312c1ab2ab418be65165077cf03f02ebeeaa55ab195ab7c1f47dce810de2cb` |
| `negative/02_non_bool_branch_cond.laras` | `SEM_TYPE_MISMATCH` (`u8` condition in `if`) | `e125d269c594a88c1f92beaefe07111476e62ce75de9859862372525587ee3c8` |
| `negative/03_use_before_init.laras` | `SEM_UNINIT_READ` (direct read before init) | `c2a58fc3af73bc9296233075b9cb66d82250d854af1c61f4d5bd91e826c8f1e2` |
| `negative/04_branch_join_uninit.laras` | `SEM_UNINIT_READ` (init only in `if` arm) | `a9599739d380978587aa94941ae958208b6691f412e88f79b25ceba538b9b5e9` |
| `negative/05_invalid_branch_target.laras` | `SEM_BAD_CONTROL` (`jump missing_label`) | `a55c73740c08409f5b543ce6a64c4ac066f13e250ab04829ca5b43ce84c2a16f` |
| `negative/06_break_outside_loop.laras` | `SEM_BAD_CONTROL` (`break` outside loop) | `660e7ef867a54e78a3184ca0c681917cfed4162c3f6074914e7418bd018bef75` |
| `negative/07_unapproved_target_note.laras` | `TARGET_POLICY_OR_DEFERRED_FEATURE_DENIAL` (valid syntax; harness policy denial) | `00f891ab8a4e577e5ecfa736929203fe2eff9010ac473bd0795db58b5dd31871` |

## Oracle Data

| File | Purpose | SHA-256 |
|---|---|---|
| `expected.json` | Machine-readable expected values, trap semantics, held-out seeds, and negative-control classes | `c2240b06533e9259efe22c0f1811aaf35e6d80a6f0fadb150847abc2401c634a` |
