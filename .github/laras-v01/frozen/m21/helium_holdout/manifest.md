# Helium Medium Independent Holdout Suite (M21)

Frozen independent holdout cases distinct from `tests/m14_m21/helium_corpus/`.

| File | SHA-256 | Entry Function | Test Inputs | Mathematical Expected Result |
|---|---|---|---|---|
| `01_u64_sub_mul_expr.laras` | `2dcf1d992f0aa3f3eb7f8803c13408b70839400df89607e27c2de102068a240d` | `compute_u64` | `20,7,5` | `(20 - 7) * 5 - (7 + 3) = 55` |
| `02_loop_with_branch.laras` | `2775eaf0324a1517343f00e91028674ac65c7dcf3233315e71266c31d62226b2` | `weighted_step` | `6,4` | `2 + 4 + 6 + 9 + 10 + 11 = 42` |
| `02_loop_with_branch.laras` | `2775eaf0324a1517343f00e91028674ac65c7dcf3233315e71266c31d62226b2` | `weighted_step` | `0,4` | `0` (empty loop) |
| `03_u8_checked_overflow.laras` | `0887ecd2fe33eb1354079997b1febb4dc2590143ade7d26e0f6297ddaf8764d8` | `checked_sub_add_u8` | `250,50,55` | `200 + 55 = 255` (normal max) |
| `03_u8_checked_overflow.laras` | `0887ecd2fe33eb1354079997b1febb4dc2590143ade7d26e0f6297ddaf8764d8` | `checked_sub_add_u8` | `250,50,56` | `ud2` trap (`SIGILL` / exit `132`) |
| `03_u8_checked_overflow.laras` | `0887ecd2fe33eb1354079997b1febb4dc2590143ade7d26e0f6297ddaf8764d8` | `checked_sub_add_u8` | `10,11,0` | `ud2` trap (`SIGILL` / exit `132`) |
