# Documentation build

Run from the repository root with the full CLI. Edit navigation in
[config.laras](config.laras). The repository index is checked in so readers
can browse before installing Laras. No project manifest is required.

```sh
laras build tools/docs/config.laras docs-nav
./docs-nav > docs/README.md
laras doc --json library/core/core.laras
laras doc --check library/core/core.laras
```

For the optional themed site, generate the adapter for Zensical.
The server reads static files from `site/` at http://127.0.0.1:8080/.
The vendored Scalar viewer reads its sibling OpenAPI file. Inventory paths
describe a separate example service.

```sh
./docs-nav --site > zensical.toml
zensical build
mkdir -p site/api
laras doc --json library/core/core.laras > site/api/module.json
laras run tools/docs/serve_docs.laras
```

The [specification tools](../spec_check/) render AGENTS, philosophy and
roadmap from model_entries.tsv and the register from register_model.tsv.
Run each renderer with no arguments to compare, or with `--write` to update.
Keep prose, decisions and historical test evidence in their original sources.

## Compatibility

Documentation configuration is Laras source. The project manifest uses the same language in the project root. This generator lives in tools/docs and runs as a standalone program. The old
OpenAPI example described a `larasdoc/v1` envelope with `format`, `source`
and `items`. The current CLI emits `schema`, `module_doc`, `items` and
diagnostic counters. The static site serves files without running the CLI.


## Pinned declarations

The CLI reads [pinned declaration comments](../../docs/reference/pinned.md)
when a public declaration lacks an inline comment. Use repository-relative
paths from the repository root. Each record starts with the exact file path,
a hash sign, the symbol and a space. Keep fixtures and snapshot inputs byte
identical. New application code uses inline comments.
