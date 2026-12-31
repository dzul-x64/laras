# Design decisions

The [philosophy](../spec/Laras_Philosophy.md) defines the design. The [roadmap](../spec/Laras_Roadmap.md) describes how to demonstrate it.

Native is the primary target. C and WebAssembly are strategic targets with separate execution requirements. Each consumes the same language semantics. An unsupported operation needs a target-specific diagnostic.

PACE manages storage. GPMDI explores when changing a representation is worth the cost. Moving a buffer still has to preserve the collection contract, ownership and memory budget.

Inventory is the integration workload. CVN is the first planned flagship after B12. Its first example connects an average to the values, sum and count it came from. A fractional average must survive translation.
