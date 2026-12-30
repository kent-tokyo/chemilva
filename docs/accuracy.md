# Mixture classification: comparison with another implementation

**English** | [日本語](accuracy_ja.md)

How often `chemilva-classify` (CLP rule book) gives the same result as
[go-clp](https://github.com/cpouldev/go-clp) v0.1.0 on generated mixtures.
This is **agreement between two implementations, not accuracy** against an
authority: neither side is taken as right where the regulation is silent.

## Result

Measured on 2026-12-30 with 2,000 synthetic mixtures (13 hazard classes each,
seed 20261229).

| Measure | Result |
|---|---|
| Results compared | 26,000 |
| Same category | 25,327 (97.41 %) |
| Understood differences | 673 (2.59 %) |
| Unexplained differences | 0 |
| `undetermined` | 0 |
| Inputs refused | 0 |

The understood differences:

| Count | Difference |
|---|---|
| 648 | go-clp returns one aquatic class, so Acute 1 hides the chronic one |
| 25 | go-clp adds the specific target organ toxicity ingredients of a category together; Annex I 3.8.3.4.1 and Table 3.8.3 test each ingredient |

## What this does not show

- Categories are compared **by their digit only**: go-clp does not derive 1A, 1B
  or 1C, so sub-categories are not checked by this comparison.
- Every generated ingredient states every class, so missing data is not
  exercised here. That behaviour is covered by the tests of `chemilva-classify`.
- The mixtures are synthetic, not real products.
- Every concentration is a single value; mixtures with concentration ranges are
  not compared (see [acute-ranges.md](acute-ranges.md)).
- The JIS rule book is not compared, and there is no comparison with
  NITE-Gmiccs.

## Reproduce it

See [`scripts/checks/crosscheck_go_clp`](../scripts/checks/crosscheck_go_clp/README.md).
