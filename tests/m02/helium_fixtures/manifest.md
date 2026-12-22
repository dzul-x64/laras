# M02 / PO-02 Helium Independent Oracle Fixtures Manifest

Independent frozen acceptance fixtures authored from `Human_Oriented_Verified_Assembly_Specification_v0.1.md` Sections 2–4 (lines 150–250).
All 20 `.laras` files (8 positive, 12 negative) pass `./compiler/target/release/laras check-syntax`.

## Positive Evaluation Cases

| file | fn | args | expected |
|---|---|---|---|
| positive/01_checked_and_wrapping.laras | checked_add_u8 | 200,55 | VAL 255 |
| positive/01_checked_and_wrapping.laras | checked_add_u8 | 200,56 | TRAP OVERFLOW |
| positive/01_checked_and_wrapping.laras | wrap_add_u8 | 200,100 | VAL 44 |
| positive/01_checked_and_wrapping.laras | wrap_sub_u8 | 0,1 | VAL 255 |
| positive/01_checked_and_wrapping.laras | wrap_mul_u8 | 20,20 | VAL 144 |
| positive/02_widening_and_casts.laras | widen_u8_u32 | 255,1 | VAL 256 |
| positive/02_widening_and_casts.laras | widen_u8_i16 | 200,-100 | VAL 100 |
| positive/02_widening_and_casts.laras | widen_u32_i32 | 4294967295,-1 | VAL 4294967294 |
| positive/02_widening_and_casts.laras | cast_to_u8 | 255 | VAL 255 |
| positive/02_widening_and_casts.laras | cast_to_u8 | 256 | TRAP CONV_OVERFLOW |
| positive/02_widening_and_casts.laras | cast_to_u8 | -1 | TRAP CONV_OVERFLOW |
| positive/03_div_rem_extremes.laras | div_i8 | -7,2 | VAL -3 |
| positive/03_div_rem_extremes.laras | rem_i8 | -7,2 | VAL -1 |
| positive/03_div_rem_extremes.laras | div_i8 | 7,-2 | VAL -3 |
| positive/03_div_rem_extremes.laras | rem_i8 | 7,-2 | VAL 1 |
| positive/03_div_rem_extremes.laras | div_i8 | 5,0 | TRAP DIV_BY_ZERO |
| positive/03_div_rem_extremes.laras | rem_i8 | 5,0 | TRAP DIV_BY_ZERO |
| positive/03_div_rem_extremes.laras | div_i8 | -128,-1 | TRAP OVERFLOW |
| positive/03_div_rem_extremes.laras | rem_i8 | -128,-1 | TRAP OVERFLOW |
| positive/04_shifts.laras | shl_u8 | 1,7 | VAL 128 |
| positive/04_shifts.laras | shl_u8 | 129,1 | VAL 2 |
| positive/04_shifts.laras | shl_u8 | 1,8 | TRAP SHIFT_OOB |
| positive/04_shifts.laras | shl_u8 | 1,-1 | TRAP SHIFT_OOB |
| positive/04_shifts.laras | shr_u8 | 255,4 | VAL 15 |
| positive/04_shifts.laras | shr_u8 | 1,8 | TRAP SHIFT_OOB |
| positive/04_shifts.laras | shr_i8 | -8,1 | VAL -4 |
| positive/04_shifts.laras | shr_i8 | -1,7 | VAL -1 |
| positive/04_shifts.laras | shr_i8 | -1,8 | TRAP SHIFT_OOB |
| positive/05_short_circuit_and_order.laras | sc_and | false,0 | VAL false |
| positive/05_short_circuit_and_order.laras | sc_and | true,0 | TRAP DIV_BY_ZERO |
| positive/05_short_circuit_and_order.laras | sc_and | true,2 | VAL true |
| positive/05_short_circuit_and_order.laras | sc_or | true,0 | VAL true |
| positive/05_short_circuit_and_order.laras | sc_or | false,0 | TRAP DIV_BY_ZERO |
| positive/05_short_circuit_and_order.laras | left_to_right_trap | 0,255 | TRAP DIV_BY_ZERO |
| positive/05_short_circuit_and_order.laras | left_to_right_trap | 2,255 | TRAP OVERFLOW |
| positive/05_short_circuit_and_order.laras | left_to_right_trap | 2,10 | VAL 11 |
| positive/06_control_flow_and_loops.laras | sum_to | 0 | VAL 0 |
| positive/06_control_flow_and_loops.laras | sum_to | 5 | VAL 15 |
| positive/06_control_flow_and_loops.laras | branch_init | true | VAL 10 |
| positive/06_control_flow_and_loops.laras | branch_init | false | VAL 20 |
| positive/06_control_flow_and_loops.laras | sibling_scopes | true | VAL 7 |
| positive/06_control_flow_and_loops.laras | sibling_scopes | false | VAL 9 |
| positive/07_labels_and_valid_jump.laras | valid_jump | true | VAL 42 |
| positive/07_labels_and_valid_jump.laras | valid_jump | false | VAL 7 |
| positive/08_contextual_inference.laras | ctx_demo | - | VAL 255 |
| positive/08_contextual_inference.laras | default_i64 | - | VAL 42 |
| positive/08_contextual_inference.laras | call_helper | 41 | VAL 42 |

## Positive Fixture Checksums (SHA-256)

| file | sha256 |
|---|---|
| positive/01_checked_and_wrapping.laras | 260cf6d050c0ac84f75af133fc9330627cc8c0eb5d8ed827c107110d9f1baeee |
| positive/02_widening_and_casts.laras | 65b33af785305aca741475fd339d8fdc3d467e499e595d408d235f0230185587 |
| positive/03_div_rem_extremes.laras | 179e4ced1a7b403e4d987c0fbc93eb7c93f0abd8d33a145e4579ba2eb9a3ad38 |
| positive/04_shifts.laras | 665624c70b430f7c0a74ea8f1fcfcbbcee54f3c4076ae51053143b291e9e9fdf |
| positive/05_short_circuit_and_order.laras | 1bbe2342cbb9896812fcb05b00975503759329416192ef61ff26168de85f2e2c |
| positive/06_control_flow_and_loops.laras | 2f094e46e235cf781df9411dfa36c6939aec9731047a32cef1297fe0bc7ed69b |
| positive/07_labels_and_valid_jump.laras | 49dd4954cf566be09d345252aad14dcd85793abbad8ce59630ee42a2b69217d1 |
| positive/08_contextual_inference.laras | 08bdeba3184ffcbbcba6cc3b95ff3be26a9cb56e5a8c9dd47af3c5cbd27f493a |

## Negative Fixtures

| file | purpose | expected | class | sha256 |
|---|---|---|---|---|
| negative/01_shadowing.laras | Inner scope shadows active parent binding `x` | REJECT | SEM_SHADOW | ffebbc87b2e8b775093f428003ff1e1d3e5ab2845da07e32fc84aa290b13ada0 |
| negative/02_uninit_read.laras | Direct read of uninitialized immutable binding `x` | REJECT | SEM_UNINIT_READ | 6b7ad2d980298e260d8d65f6df4e2812d9286b9f4c90951e36aea2aae947c875 |
| negative/03_loop_join_uninit.laras | Binding initialized only inside `while` loop body, read after loop | REJECT | SEM_UNINIT_READ | b9a4db7b500c86ab148b678a4308fb29e251c90917d0f3d4616fa91ea986eb4a |
| negative/04_branch_join_uninit.laras | Binding initialized only in `if` branch with no `else`, read after `if` | REJECT | SEM_UNINIT_READ | 9f019a7e87cc8eeaddc4e019e6a15f66efa303748337cf57536a4fa823e59770 |
| negative/05_jump_over_init.laras | `jump target` bypasses initializing assignment to `x` before read at `target:` | REJECT | SEM_UNINIT_READ | af04ea029e9d8dcdc2cd769b326269e51459b1df6f9194c7994ca0f079b6ac38 |
| negative/06_immut_reassign.laras | Reassignment of already-initialized immutable binding `x` | REJECT | SEM_IMMUT_ASSIGN | 3129f70d364e72146b3adaef4e6d8ec1b4384175f5f53f8db0d69e9166c3efb5 |
| negative/07_i64_u64_mismatch.laras | Binary `+` on `i64` and `u64` with no unique common lossless type | REJECT | SEM_TYPE_MISMATCH | 32e9d170938fa5c95f98ed9d5eb974deb306ab88f1a51325abadd3f0164d2d78 |
| negative/08_non_bool_cond.laras | Non-boolean `u32` used as `if` condition | REJECT | SEM_TYPE_MISMATCH | f4c34a8f847c471d5698d84c0d56f6cb31811294feccfd050b13a5c022fe6837 |
| negative/09_lit_out_of_range.laras | Integer literal `256` out of range for `u8` | REJECT | SEM_LIT_RANGE | db745397ff7d8a95ded2f5e3ed14cad71df612685f0c73db110fc3e470b5dc66 |
| negative/10_break_outside_loop.laras | `break` statement outside any `while` loop | REJECT | SEM_BAD_CONTROL | 0ce040dac2283b12bcbc6c66cb350e428de82a9d95f3b95256cd516e89d3d7cd |
| negative/11_pub_missing_ret.laras | Public function missing explicit return type | REJECT | SEM_PUB_RET | f146c93f7d30c2dc5b2cc8f31acf165f68ebd9316738ebe943e346602f329706 |
| negative/12_void_binding.laras | Storable binding declared with type `void` | REJECT | SEM_VOID_VALUE | 3c6bb7736f38e451cfdbca113f6b78a4da79c5329bbef81dd2de49e5394b553a |
