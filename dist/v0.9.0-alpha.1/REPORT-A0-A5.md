# HOVA v0.9 public alpha • A0–A5 terminal report

Date: 2026-12-22. Candidate: `85e17a65179d15e9c2677a34916c5901d2804bd1`.
Work branch `release/v0.9-alpha.1`, implementation commit `d49f894` (pushed to
`dzul-x64/programming-language`). The archive was built from that commit.
License: Apache-2.0, Copyright 2026 Dzulkifli Anwar.

## Result

**READY TO PUBLISH** (local proof). A1 and the public part of A5 need the
release to exist; the release itself has not been created.

| ID | Status | Evidence |
|---|---|---|
| A0 | PROVEN | `hova --version` → `hova 0.9.0-alpha.1`; `hova --help` → rc 0, lists `new`, `lock`, `build-project`; locked release build of `hova-cli`; target Linux x86-64 baseline64 SysV profile 0.5 |
| A1 | NOT PROVEN | local archive `hova-0.9.0-alpha.1-linux-x86_64.tar.gz` sha256 `1bfebf5f4f473c7ca778484b7d13ab9e5f0d7af81dd5f02c8f1c4fc1640be87d` with `.sha256`; no public URL yet, so anonymous download cannot be tested |
| A2 | PROVEN LOCALLY | official `smoke.sh` passed: extract into `$HOME/path with spaces/hova-...`, ordinary user, no checkout or Rust; uninstall removed only that prefix and kept `$HOME/keep` |
| A3 | PROVEN LOCALLY | smoke: `hova new hello` → `check-project` → `build-project` → ELF64 x86-64 → `Hello, HOVA!` + LF, exit 0; produced program is static ET_EXEC (`ldd`: not a dynamic executable) |
| A4 | PROVEN LOCALLY | smoke: edit `33, 10`→`63, 10`; stale lock rejected with a lock diagnostic and no output; `hova lock`; changed output `Hello, HOVA?`; broken source → `PROJECT_ERR SYNTAX` with span, no panic, no output; restore → lock → build → run |
| A5 | PARTIAL | `README.md` quickstart and `docs/RELEASE-v0.9.0-alpha.1.md` are in the branch; the quickstart cannot be executed from a public download before publication. A clean Ubuntu 24.04 host was not available, so install proof is local, not clean-host |

## Assets (ready to upload)

- `hova-0.9.0-alpha.1-linux-x86_64.tar.gz`
  - sha256 `1bfebf5f4f473c7ca778484b7d13ab9e5f0d7af81dd5f02c8f1c4fc1640be87d`
- `hova-0.9.0-alpha.1-linux-x86_64.tar.gz.sha256`

Archive members: 13, all under the package directory, regular files and
directories only, no traversal or symlinks (checked by `tools/package-alpha.sh`).
Contents: `bin/hova` (0755), `share/hova/sysroot/linux/linux.hova`, `README.md`,
`VERSION.md`, `LICENSE`, `NOTICE`.

Runtime facts for the driver: ELF64 PIE x86-64, dynamically linked against
glibc and `libgcc_s.so.1`. The produced user programs are static ET_EXEC.
GNU `ld` must be in PATH to link a project.

## Verification run

- `cargo test --locked -p hova-cli`: 59 unit + 6 integration tests, all pass.
- `bash smoke.sh <archive>`: "Local archive smoke completed."
- `hova --version` first line is exactly `hova 0.9.0-alpha.1`.

## Remaining before PUBLISHED

1. Clean Ubuntu 24.04 x86-64 host without the repo or Rust for an independent
   install test (not available here).
2. Create the `v0.9.0-alpha.1` prerelease and re-download both assets
   anonymously, then run the quickstart from the public URL.

## Publication commands

```bash
gh release create v0.9.0-alpha.1 \
  dist/v0.9.0-alpha.1/hova-0.9.0-alpha.1-linux-x86_64.tar.gz \
  dist/v0.9.0-alpha.1/hova-0.9.0-alpha.1-linux-x86_64.tar.gz.sha256 \
  --target d49f894 --prerelease --title "HOVA v0.9.0-alpha.1" \
  --notes-file docs/RELEASE-v0.9.0-alpha.1.md
```

Do not move the stable latest release and do not merge into `main`.
