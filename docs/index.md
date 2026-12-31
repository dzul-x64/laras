# Laras Documentation

**Laras** is a native, general-purpose single language designed so people can read and ship software with safety, truthful diagnostics, visible cost, deterministic cleanup, and fast feedback.

## Quick Links

- **API Reference (Scalar):** [Open interactive API Reference](reference/api/index.html) — 3-column offline OpenAPI 3.1 viewer served locally by `laras doc --serve`.
- **Book:** [Read the Laras Book](book/README.md)
- **Cookbook:** [Practical recipes](cookbook/README.md)
- **Layers (L1–L5):** [Enterprise domain examples](layers/README.md) · [Progress tracker](layers/ENTERPRISE_DOMAINS_PROGRESS.md)
- **Internals:** [Compiler Optimization Plan](internals/COMPILER_OPTIMIZATION_PLAN.md) · [Rustc Parity Roadmap](internals/RUSTC_PARITY_ROADMAP.md)
- **Design:** [Deferred Features Design](design/DEFERRED_FEATURES_DESIGN.md)
- **Reference:** [Editors (Zed / LSP)](reference/EDITORS.md) · [Style Guide](reference/STYLE.md)

## Local Hosting

```bash
# Build Zensical portal
zensical build

# Export Laras module docs to JSON/HTML
laras doc library/core/core.laras --format=json

# Serve docs locally in your browser (default 127.0.0.1:8080)
laras doc --serve
```
