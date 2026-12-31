# Reading the language reference

Use the [language specification](../spec/Laras_Language_Specification.md) for precise rules and the [active decisions](../spec/Laras_Philosophy.md) for later amendments. Check the [roadmap](../spec/Laras_Roadmap.md) before assuming a feature is available.

| Form in the examples | Meaning |
|---|---|
| `score: u64` | A parameter with an unsigned 64-bit integer type |
| `-> bool` | A Boolean result |
| `mut scores: List<u64> := []` | A mutable list initialized empty |
| `scores.iter().filter(passed).count()` | Count items for which the predicate returns true |
| `scores.free()` | Release the list after its last use |

The score example calls the predicate once per visited item. Filtering keeps the original values. Counting consumes the iterator. The owner remains responsible for its storage. See the [worked example](../cookbook/README.md).
