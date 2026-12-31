# Mixture classification: comparison with another implementation

**English** | [日本語](accuracy_ja.md)

How often `chemilva-classify` (CLP rule book) gives the same result as
[go-clp](https://github.com/cpouldev/go-clp) v0.1.0 on generated mixtures.
This is **agreement between two implementations, not accuracy** against an
authority: neither side is taken as right where the regulation is silent.
The figures below are kept in
[`validation/results/classification-accuracy.json`](../validation/results/classification-accuracy.json)
and re-checked in CI; a test fails if this page and that file disagree.

## Single concentrations

Measured on 2026-12-31 with 10,000 synthetic mixtures (13 hazard classes each,
seed 20261229). Every result is counted once.

| Measure | Result |
|---|---|
| Results compared | 130,000 |
| Same category | 96,481 (74.22 %) |
| Same digit, sub-category (1A, 1B, 1C) not compared | 30,384 (23.37 %) |
| Understood differences | 3,135 (2.41 %) |
| Unexplained differences | 0 |
| `undetermined` (held) | 0 |
| Inputs refused | 0 |

Same category and same digit together are 126,865 of 130,000
(97.59 %); the understood differences are not subtracted.
The count per endpoint is in the JSON file.

The understood differences, each decided from the input:

| Count | Difference |
|---|---|
| 3,031 | go-clp returns one aquatic class, so Acute 1 hides the chronic one |
| 103 | go-clp adds the specific target organ toxicity ingredients of a category together; Annex I 3.8.3.4.1 and Table 3.8.3 test each ingredient |
| 1 | chemilva leaves out aspiration ingredients below the 1 % relevant-ingredient limit (JIS Z 7252 states the same limit); go-clp adds them to the 10 % total. Not settled against the CLP text |

## Concentration ranges

1,000 mixtures with ranges; 20 compositions inside the ranges, each adding up to 100 %
(uniform, at the corners, one ingredient pushed to an end), were classified by
go-clp: 260,000 compositions. A determinate verdict must equal go-clp at every
point; a held verdict must contain every point between `at_lower` and `at_upper`.

| Measure | Result |
|---|---|
| Verdicts (13 per mixture) | 13,000 |
| Determinate | 12,261 (94.32 %) |
| Held (`straddles`) | 739 (5.68 %) |
| Held, and the sample reached both ends | 586 |
| Held for another reason, or refused | 0 |
| Compositions outside the verdict | 0 |
| Compositions differing for a reason listed above | 6,376 |

A held verdict whose sample did not reach both ends may be wider than needed;
a sample can only show a lower bound of the span.

## Missing information

The same mixtures with one ingredient no longer stating an endpoint, or left out
of a mixture that is then not complete (21,975 variants of 2,000 mixtures).
A result that was reached must not become "not classified".

| Variant | Still classified | Held | Lost without being held |
|---|---|---|---|
| Ingredient does not state the endpoint | 8,495 | 7,960 | 0 |
| Ingredient left out, mixture not complete | 4,135 | 1,385 | 0 |

## Inputs that must not be classified

10 malformed inputs (minimum above maximum, sums above 100 %, mole percent, duplicate
ids, ...): 9 refused, 1 held, 0 classified.

## What this does not show

- go-clp does not derive sub-categories, so those are compared by their digit only.
- Mixtures are synthetic, not real products. Every ingredient states every class
  in the single and range parts, so the range comparison cannot reach the
  unknown-ingredient branch of the acute toxicity formula (go-clp has no such
  notion). That branch is covered by `tests/acute_search.rs` and the Lean model
  ([acute-ranges.md](acute-ranges.md)).
- A hand-derived set of 50 JIS Z 7252 cases ([`validation/jis-mixtures`](../validation/jis-mixtures/cases.json))
  is checked in `cargo test`. NITE-Gmiccs has **not** been compared: its results
  need NITE's permission to be used ([how to prepare it](../scripts/checks/nite_gmiccs/README.md)).
- Real safety data sheets have **not** been used. NIST's public SDSs state the
  classification of a product and the nominal concentration of each component,
  but not each component's classification; a rigorous comparison needs those
  from the CLP Annex VI list, and the US classification differs from CLP.

## Reproduce it

See [`scripts/checks/crosscheck_go_clp`](../scripts/checks/crosscheck_go_clp/README.md).
