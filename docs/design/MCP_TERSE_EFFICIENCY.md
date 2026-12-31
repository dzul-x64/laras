# MCP & TERSE Efficiency & Security Boundary (Domain 06)

> **Baseline:** `main` @ `ba468ec` (Void Linux x86-64).
> **Adapter:** `tools/mcp/main.laras` (native pure-Laras `stdio`, no daemon, no external runtime, no ASEP).

## Security Boundary (Verified by `MCP_VERIFY: 11/11`)

- Default mode is **read-only** (4 inspection tools).
- `laras_check` and `laras_test` require explicit `--allow-exec` at startup.
- Path validation rejects absolute escapes and symlink escapes outside the workspace root.
- No arbitrary shell tool is exposed.
- Repository content is treated as untrusted data; MCP/TERSE output never grants action authority.

## Token-Cost Probe (Reproducible)

Probe compared framing `initialize` + `tools/list` + `tools/call (laras_context query="run_layers")` against reading `tools/harness/run_layers.laras` + `tools/harness/layers_manifest.tsv` directly:

| Payload | Bytes | Est. Tokens (`bytes / 4`) |
|---|---:|---:|
| MCP `initialize` + `tools/list` + `laras_context` response | `284` | **`71`** |
| Full raw files (`run_layers.laras` + `layers_manifest.tsv`) | `22328` | **`5582`** |

## Verifier Isolation Limit (Honest Gap)

- `tools/mcp/main.laras` restricts access inside the MCP adapter process.
- True **write isolation** of an independent verifier outside the implementing agent's filesystem permissions still requires host/sandbox enforcement (OS user separation or read-only mount), which is outside the MCP adapter itself.
