# Count scores at or above a cutoff

Save this complete program as `scores.laras` in an empty directory. It counts grades meeting an inclusive cutoff of 60.

```laras
fn passed(score: u64) -> bool:
    return score >= 60

fn main() -> u64:
    mut scores: List<u64> := []

    scores.add(45)
    scores.add(80)
    scores.add(90)

    println(scores.iter().filter(passed).count())

    scores.free()
    return 0
```

```sh
laras check scores.laras
laras run scores.laras
```

Expect `CHECK: OK` followed by `2`. The predicate returns true for each qualifying score.

| Input | Predicate at cutoff 60 | Running count |
|---|---|---|
| 45 | false | 0 |
| 80 | true | 1 |
| 90 | true | 2 |

The program prints `2`. Replace 45 with 60. An inclusive cutoff now counts all three scores. Remove all three calls to `add` to exercise the empty case. The count should be zero. Keep the release after counting.
