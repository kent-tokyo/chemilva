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
oral route, 4-core container, rustc 1.100.1; 10 samples, 2026-12-31). The ranges
of the benchmark differ by the kind of mixture: 0 to 98/n % for an incomplete
one, so that the 100 % limit never applies, and 0 to 200/n % for a complete one,
so that the 100 % plane cuts the box. "Before" is chemilva 0.9.1, "now" is this
version, both measured in the same environment.

| ranged components | incomplete, before | incomplete, now | complete, before | complete, now |
|---|---|---|---|---|
| 2 | 9.3 µs | 8.1 µs | 9.1 µs | 9.4 µs |
| 5 | 15.8 µs | 13.2 µs | 12.8 µs | 13.2 µs |
| 8 | 78 µs | 30 µs | 66 µs | 28 µs |
| 10 | 263 µs | 91 µs | 290 µs | 77 µs |
| 12 | 1.25 ms | 0.36 ms | 0.68 ms | 0.18 ms |
| 14 | 5.6 ms | 1.5 ms | 3.2 ms | 0.71 ms |

Beyond the limit of 14, measured the same way (2026-12-31, chemilva 0.10.0):

| components | every concentration a single value | every concentration a range |
|---|---|---|
| 16 | 14 µs | 16 µs, `undetermined` (`limit_reached`) |
| 20 | 17 µs | 17 µs, `undetermined` (`limit_reached`) |
| 24 | 19 µs | 19 µs, `undetermined` (`limit_reached`) |

With single values there is nothing to search: the time is the classification of all
endpoints, and grows only with the number of ingredients. With more than 14 ranges the
search is not started, so the time says nothing about its cost, and the result is
held. The limit is a cost bound, not a property of the rule: the Lean model
(`formal/classify`) shows that a search needs at most one free ingredient per slope
class (`Search.lean`), and that the two left free can be moved onto the limits of the
sum and of the unknown share (`Pin.lean`), but the engine does not use that reduction yet.

Neighbouring corners differ in one component, so the sums (total, unknown share,
concentration / ATE) are updated by that component instead of being added up
again, and branches that cannot meet the limit on the total are left out as a
whole. The updated concentration / ATE sum is only used to pass over a composition
that lies inside the span already found by more than the rounding error; the
category of every other composition comes from the full formula. The compositions
counted, and the results, are the same as in 0.9.1. Time in WebAssembly is
recorded by the JavaScript test as a diagnostic.

## What is not shown

- The comparison with go-clp ([accuracy.md](accuracy.md)) uses single
  concentrations, so it does not cover ranges. Ranges are covered by the tests of
  `chemilva-classify` (`tests/acute_search.rs`): compositions sampled inside the
  ranges are checked against the reported span.
- The Lean model in `formal/classify` shows that the two ends are not enough
  (`Classify.endpoints_do_not_decide`) and proves one step of the argument for
  the search (`Classify/Search.lean`): for any number of ingredients, a
  composition can be replaced by one with the same sum and unknown share, a linear
  score that is not larger (or not smaller), and at most one ingredient of each
  slope class strictly inside its range. The two left can be moved
  onto corners, or onto the 100 % or 10 % plane, without raising the score
  (`Classify/Pin.lean`). It does **not** prove that the Rust code builds all of
  these compositions.
- A single composition with exactly 10 % unknown uses formula 1. With ranges, a
  composition on the 10 % plane is evaluated with both formulas, which can hold a
  result that no composition above 10 % would change.
