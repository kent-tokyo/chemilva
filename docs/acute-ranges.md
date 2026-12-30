# Acute toxicity of a mixture with concentration ranges

**English** | [日本語](acute-ranges_ja.md)

When an ingredient's concentration is a range, `chemilva-classify` does not
calculate the acute toxicity at the minimum and maximum only. The result is not
monotone in the concentrations: above 10 % of unknown acute toxicity the
numerator of the additivity formula (CLP 3.1.3.6.1) drops from 100 to
100 minus the unknown share, so a composition inside the ranges can fall in a
category that neither end reaches.

## What is searched

The ATE of the mixture is a ratio of linear functions of the concentrations in
each of the two regions (unknown share at most 10 %, and above). Its extremes
therefore lie at corners of the **feasible region**: the box of the ranges, cut by

- the limit on the sum of the concentrations: at most 100 %, and exactly 100 %
  when `complete` is true;
- the plane where the unknown share is exactly 10 %.

Every corner is evaluated: corners of the box, box edges meeting the 100 %
plane, box edges meeting the 10 % plane, and box faces meeting both. Compositions
that add up to more than 100 % are not evaluated.

The least severe and the most severe category found are compared. If they are the
same the result is that category (or `not_classified`); otherwise the verdict is
`undetermined` (`straddles`). In that verdict `at_lower` is the **least severe**
and `at_upper` the **most severe** result found anywhere in the ranges. They are
not the results at the minimum and the maximum concentrations; the names are kept
for compatibility.

More than 14 components with a range give `undetermined` (`missing_input`): the
work grows with every ranged component, and a larger search would not be bounded.

## What the result reports

The outcome of an acute toxicity route with ranges carries `search`:

| field | meaning |
|---|---|
| `ranged_components` | components whose concentration is a range |
| `points_evaluated` | compositions evaluated (the search stops early when category 1 and "none" have both been found) |
| `limit_reached` | more ranged components than the limit of 14 |
| `total_limited` | the 100 % limit restricted the search |

`search` is absent when every concentration is a single value.

## Cost

Measured with `cargo bench -p chemilva-classify` (criterion, release profile, one
oral route, ingredients with a range of 0 to 98/n %, 4-core container, rustc
1.100.1; median of 10 samples, 2026-12-30). "Before" is chemilva 0.8.0, which
searched the corners of the box twice (once for each side) and not the 100 %
plane.

| ranged components | incomplete, before | incomplete, now | complete, before | complete, now |
|---|---|---|---|---|
| 2 | 7.0 µs | 7.1 µs | 11 µs | 6.8 µs |
| 5 | 17 µs | 12 µs | 16.5 µs | 11.9 µs |
| 8 | 161 µs | 106 µs | 44 µs | 97 µs |
| 10 | 784 µs | 555 µs | 247 µs | 669 µs |
| 12 | 5.1 ms | 2.5 ms | 1.2 ms | 2.4 ms |
| 14 | 28.5 ms | 14.2 ms | 5.1 ms | 11.8 ms |

An incomplete mixture is about twice as fast (one search instead of two). A
complete mixture is slower than before, because its search region is the 100 %
plane itself and is searched at its corners; before, compositions that cannot
exist were evaluated instead of these. Time in WebAssembly was not measured in
this environment (no wasm toolchain); the JavaScript test records the time of a
10-component mixture as a diagnostic.

## What is not shown

- The comparison with go-clp ([accuracy.md](accuracy.md)) uses single
  concentrations, so it does not cover ranges. Ranges are covered by the tests of
  `chemilva-classify` (`tests/acute_search.rs`): compositions sampled inside the
  ranges are checked against the reported span.
- The Lean model in `formal/classify` shows that the two ends are not enough
  (`Classify.endpoints_do_not_decide`); it does not prove that the search is
  complete.
