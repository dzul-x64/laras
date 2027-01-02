# Documentation style

Keep the author's voice in the project introduction. Use direct, neutral English in guides, diagnostics, API contracts and security guidance. Give each fact one authoritative home. Link to it from other pages. For identifier naming rules, allowed acronyms, units, and abbreviation hints, see [Laras_API_Guidelines.md](../spec/Laras_API_Guidelines.md#3-naming-convention).

Use `#!` for module intent, `##` for declarations and `#` for a local invariant. Explain observable behavior first. Add parameters when their meaning is unclear, then include only relevant details about return values, failure, traps, ownership, invalidation, effects, allocation, complexity, safety and platform limits. State the conditions behind a complexity bound. Never infer a cost from an API name.

```laras
## Return true when the score reaches the inclusive cutoff of 60.
fn passed(score: u64) -> bool:
    return score >= 60
```

This fragment belongs inside a complete example. Run the surrounding program for scores 59 and 60. Keep examples reproducible and label proposed syntax. Larasdoc should extract signatures from declarations. Handwritten documentation supplies the reasoning and constraints. Confirm supported extraction and checking options with the built CLI. Do not advertise automatic checks until exercised.

Use [the Rust Reference](https://doc.rust-lang.org/reference/) as a model for precision, [Dart](https://dart.dev/language) for task-oriented learning and [V](https://docs.vlang.io/) for compact examples. Keep development logs and transient audit outcomes outside the public guides.
