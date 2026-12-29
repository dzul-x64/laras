# Count scores at or above a cutoff

Copy the second Laras program from [What does it look like?](../../README.md#what-does-it-look-like) into `scores.laras`. Run `laras run scores.laras`.

| Input | Predicate at cutoff 60 | Running count |
|---|---|---|
| 45 | false | 0 |
| 80 | true | 1 |
| 90 | true | 2 |

The program prints `2`. Replace 45 with 60. An inclusive cutoff now counts all three scores. Remove all three calls to `add` to exercise the empty case. The count should be zero. Keep the release after counting.
