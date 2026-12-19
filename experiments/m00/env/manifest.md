# M00 environment manifest

Pinned for the M00 bounded experiment. Tool installations outside source
control live under `/home/da578/.cache/m00` (Lean via elan, Verus, ACL2 8.7
and the x86isa books) and are not committed. Earlier runs used
`/tmp/opencode/tools`; logs that mention it are historical and were not
rewritten.

## Workspace

| Item | Value |
|---|---|
| Workspace | `/home/da578/Documents/Projects/Rust/programming-language` |
| Starting revision | no VCS in the workspace; inputs pinned by SHA-256 instead |
| Dirty files at start | none tracked; only the three supplied Markdown inputs present |
| Host platform | Void Linux, Linux 6.18.68_1, x86_64 |
| CPU / memory | 4 logical cores / 11 GiB RAM (4 GiB available during runs) |

## Pinned inputs

| Input | SHA-256 |
|---|---|
| `Human_Oriented_Verified_Assembly_Implementation_Blueprint_v0.1.md` | `24c0735b730dd85a1318dff3735de1031be7c8aeb44bbb0e8ae220a69abbd997` |
| `Human_Oriented_Verified_Assembly_Specification_v0.1.md` | `67f9d293f2ace49c669a547d2615f724ba7167303009150fa810fb19a363aa9b` |
| SES repository, commit `241a33ba767c1869da1c7579b3721fe433510763` | commit ID (git-verified); local clone at `/tmp/opencode/ses` |

Both supplied Markdown digests match the required values exactly.

## Tools actually used

| Tool | Version | Provenance | Used for |
|---|---|---|---|
| Lean 4 | 4.37.1, commit `6be762c4573d467cf3159beda61a8e74cc269a36` | elan binary release, `/home/da578/.cache/m00/elan-home` | G1-G6 proof authority |
| Rust | 1.100.1 (`20ddd0171`, 2026-11-25) | rustup, pinned by `host/rust-toolchain.toml` | host prototype, oracle, emitter, tests |
| Cargo | 1.100.1 | rustup | build/replay |
| GNU objdump | Binutils 2.44 | system | independent disassembly |
| NASM | 2.16.03 | system | independent assembly comparison |
| Rocq | 9.0.0 (OCaml 5.3.0) | Void `rocq` package | comparative witness |
| ACL2 | 8.7, source commit `bc6f4f49e81a0711214a8d91f0d06e0e084d2204` | built from `acl2/acl2` tag `8.7` with SBCL at `/home/da578/.cache/m00/acl2` | comparative witness and x86isa evaluation |
| SBCL | 2.6.11.void.1 | Void `sbcl` package | ACL2 host Lisp |
| x86isa (ACL2 books) | books of ACL2 tag `8.7` | certified at `/home/da578/.cache/m00/acl2` | independent machine-model check of the supported forms |
| Verus | 0.2026.12.13.c2ee748 | upstream release archive | comparative witness |
| Sail | not installed | - | screened, deferred (see decision record) |

Licences: Lean (Apache-2.0), Rust/Cargo (MIT OR Apache-2.0), binutils
(GPL-3.0-or-later), NASM (BSD-2-Clause), Rocq (LGPL-2.1), ACL2 (BSD-3-Clause),
SBCL (Public Domain / BSD), Verus (MIT), Sail (BSD-2-Clause). Tool licences are
recorded for the experiment only; no redistribution.

## Commands

See `README.md` and `replay.sh`. Measurements are recorded in
`evidence/ledger.md`; variable timing is noted there.
