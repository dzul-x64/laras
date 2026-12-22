# M01 / PO-01 Independent Oracle Fixtures (Helium Medium)

Frozen acceptance fixtures authored independently from `Human_Oriented_Verified_Assembly_Specification_v0.1.md` Section 1 (lines 39–150) for the core M01 language subset.

- **Positive fixtures:** 8 (`ACCEPT`)
- **Negative fixtures:** 20 (`REJECT`)
- **Failure classes:** `LEX_INDENT`, `LEX_LITERAL`, `LEX_CHAR`, `PARSE_BLOCK`, `PARSE_SYNTAX`, `PARSE_AMBIG`

## Positive Fixtures (`positive/`)

| File | Purpose | Expected | SHA-256 |
|---|---|---|---|
| `positive/01_decls_and_consts.laras` | Typed/untyped `const`, `pub fn` and private `fn`, `mut` and immutable `:=`, uninitialized `x: u32`, `void` return | `ACCEPT` | `9093649e8ea4c8a162ff9fb83144b48bc08461520d129bb96d65e60be3107356` |
| `positive/02_comments_and_scope.laras` | Top-level, inline, blank, and arbitrarily indented comment-only lines ignored for indentation scope | `ACCEPT` | `b22ccaa38adfdce971592ce6f4b4375eba9264966c0024160805b0a295517fed` |
| `positive/03_control_flow.laras` | Nested `if` / `else if` / `else`, `while`, `break`, `continue`, `return` with and without value | `ACCEPT` | `524fa5d038a54d3d603c088bdbbc2732f61f63cf8e6b0f379996c2ebf6e97c3f` |
| `positive/04_labels_and_jumps.laras` | Labels (`done:\n`, `end:\n`) and `jump` coexisting with uninitialized declarations (`x: u32\n`, `y: i16\n`) | `ACCEPT` | `3b8fbc3ce340daab5307e08c5544f36cdbe6e612c48d2535937b385470d09b4c` |
| `positive/05_operators_and_precedence.laras` | Full operator precedence (`or`, `and`, `not`, comparisons, `\|`, `^`, `&`, `<<`, `>>`, `+`, `-`, `*`, `/`, `%`, `as`, unary `-`, `~`, parens) and all compound assignments (`+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `\|=`, `^=`, `<<=`, `>>=`) | `ACCEPT` | `067e7a29d158e951de6a4b9d0ca57d20ad3cc07ad1f2973d8f79f70d162b9419` |
| `positive/06_literals.laras` | Decimal (incl. leading-zero `007`), `0x`, `0b`, `0o` with `_` separators between valid digits, and `true`/`false` | `ACCEPT` | `2f2b80607e585ebbbb2fed5fdda64c1249183876034031f5284448de44816548` |
| `positive/07_qualified_calls.laras` | Local, single-qualified (`wrapping.add(a, b)`), multi-qualified, nested, and statement-level calls | `ACCEPT` | `a66b4feb83e1e3c997e72050beb6abc03ba550e6c5cd79904d1c3deaddf1f25c` |
| `positive/08_format_stress.laras` | Valid syntax with extra blank lines, trailing spaces, and varied spacing around operators/commas/colons for formatter round-trip and idempotence testing | `ACCEPT` | `da69745bc780e824b203ffae7dd6703339c135115eaa0906e648a26859ad3954` |

## Negative Fixtures (`negative/`)

| File | Purpose | Expected | Failure Class | SHA-256 |
|---|---|---|---|---|
| `negative/01_tab_indent.laras` | Tab character used for indentation | `REJECT` | `LEX_INDENT` | `e39e4ce1ef8f15ce9f9ce1974599bb1d7966c9fc053b8e7c5e00c57dcb589f7b` |
| `negative/02_two_space_indent.laras` | 2-space indentation instead of 4 spaces | `REJECT` | `LEX_INDENT` | `9a39a0b179ec429dfd4c56e98a8cbf43e784264d2b0c99c4aa8bb088175fdf7f` |
| `negative/03_three_space_indent.laras` | 3-space indentation instead of 4 spaces | `REJECT` | `LEX_INDENT` | `4616fcf33c00d8a717b1c74616312584ccd9861fcfa6c04b8a1abe0aa7072368` |
| `negative/04_five_space_indent.laras` | 5-space indentation instead of multiple of 4 spaces | `REJECT` | `LEX_INDENT` | `9e0300a2c0457907b59682889bcd67f162a251019155086884b117c5fd5c9810` |
| `negative/05_bad_dedent.laras` | Dedent to 2 spaces not matching any open indent level | `REJECT` | `LEX_INDENT` | `4b001f49edee2dd47168906f5506ee66ba6b05f5bb927c6020e0ee8899d343e9` |
| `negative/06_empty_block.laras` | Function header with empty block body | `REJECT` | `PARSE_BLOCK` | `209cef49686ecea2af9f1061accd1d64952a48f75fd15d30ff88fbd0320abd25` |
| `negative/07_label_decl_int.laras` | Ambiguous `foo: 123` (integer literal after colon, neither label nor type) | `REJECT` | `PARSE_AMBIG` | `05adee5df2bedf3350489cfaa489ef5273c348f49e44fdc1b1244d18ab06dc1a` |
| `negative/08_mut_label.laras` | Ambiguous `mut lbl:` (`mut` prefix on bare label) | `REJECT` | `PARSE_AMBIG` | `07aa9586697df2426df71bac1b0da8c704bdbfa026044c24746f696a74abcb21` |
| `negative/09_let_decl.laras` | Disallowed alternate declaration `let x = 1` | `REJECT` | `PARSE_SYNTAX` | `91ce8d68e6787b87bd0f518a7ade5e92ed5e6a0792ce5e1909e1128cb6ff1245` |
| `negative/10_var_decl.laras` | Disallowed alternate declaration `var x := 1` | `REJECT` | `PARSE_SYNTAX` | `8ca5e7c6bcc59bd8bcc33e1ad8b99708f5b4c5335fe9691d3582db9a4cbf5d46` |
| `negative/11_plusplus.laras` | Disallowed increment operator `x++` | `REJECT` | `PARSE_SYNTAX` | `bbe50d3b4877fe80a033157b90086a051738f5667a9fadc12e475374b42401c3` |
| `negative/12_brace_block.laras` | Disallowed brace block `fn f() { return 1 }` | `REJECT` | `PARSE_SYNTAX` | `c28e625c2cb62b416a664a22c53144ca2dbdb3bdaaebb8e30d5e4303dc0daf20` |
| `negative/13_bad_hex_empty.laras` | Hex prefix with no digits (`0x`) | `REJECT` | `LEX_LITERAL` | `6b033afc90002c45a8e122ce3acf131eeb908334c2005c36c64e6e1222af7d71` |
| `negative/14_bad_hex_digit.laras` | Invalid hex digits (`0xGG`) | `REJECT` | `LEX_LITERAL` | `ecb75f7bd3a794ef11704b135989bf91e9f36151a35b269202396733a4d89879` |
| `negative/15_bad_bin_digit.laras` | Out-of-radix binary digit (`0b2`) | `REJECT` | `LEX_LITERAL` | `e0ae4c5d4a183cf31b1e090919736d470eae5c0259af3976178a43522083b000` |
| `negative/16_bad_oct_digit.laras` | Out-of-radix octal digit (`0o8`) | `REJECT` | `LEX_LITERAL` | `9b24e11ef4c3b3ec72b6820cd3a9ec05beaf6394fbd44d4316dccfcc9f0801fb` |
| `negative/17_double_underscore.laras` | Consecutive underscore separators (`1__2`) | `REJECT` | `LEX_LITERAL` | `74a2e3643c63969464d7308aaf85a16957edbd177a569e18d2b3ebcb12979a38` |
| `negative/18_trailing_underscore.laras` | Trailing underscore separator (`1_`) | `REJECT` | `LEX_LITERAL` | `28234d43a2452d405a000ca7c1b5372d2814753c980c4dacc00f9f49d9f6938b` |
| `negative/19_prefix_underscore.laras` | Underscore immediately after radix prefix (`0x_1`) | `REJECT` | `LEX_LITERAL` | `da4e1a083589b3b84ddd3f19d41f46f7de10493ee32b26ec4a0affda776ef997` |
| `negative/20_unterminated_paren.laras` | Unterminated parenthesized expression `(1 + 2` | `REJECT` | `PARSE_SYNTAX` | `28bbc7e6737bd5dd729d6b2d9a1d5b8ebb6275f03dbe0b426126f2df18efc07a` |
