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
- Real safety data sheets are compared below ([Real safety data sheets](#real-safety-data-sheets));
  the mixtures of this section are synthetic.

## Real safety data sheets

93 mixtures from public safety data sheets of NIST Standard Reference
Materials, with the classes of their ingredients taken from CLP Annex VI, Table 3
(consolidated edition 2026-05-01). The selection rule, the lookup rule and
what is compared were written before the classifier was run on them
([`validation/nist-sds`](../validation/nist-sds/README.md)); the figures are in
[`validation/results/nist-sds-comparison.json`](../validation/results/nist-sds-comparison.json).

The SDS is **not the truth**: it follows the US rules (HCS 2012) and NIST's own
reading of the ingredient data, and names only the classes NIST reached. A
difference shows where to look, not which side is wrong.

Annex VI lists *harmonised* classes only, so each SDS is classified twice: in
`strict` a class it does not list is unknown, in `as listed` a class it does not
list counts as "not classified" for a substance that has an entry. The second is
an assumption; it is what a user who equates "not in Annex VI" with "not
classified" would get.

| Measure | strict | as listed |
|---|---|---|
| Comparisons (13 classes per mixture; the refused input counts once) | 1,197 | 1,197 |
| Same category | 94 | 411 |
| chemilva more severe | 44 | 33 |
| chemilva less severe | 5 | 27 |
| Held (`undetermined`) | 1,053 | 725 |
| Input refused | 1 | 1 |
| Differences without a reason | 0 | 0 |

Counting only the 273 comparisons where the SDS names a class:
same 94, chemilva more severe 3, less severe
27, held 149 (`as listed`).

Every difference has a reason computed from the input:

| Count (strict / as listed) | Reason |
|---|---|
| 19 / 21 | Acute toxicity: the additivity formula over the harmonised categories reaches a category the SDS does not state (mostly nitric and hydrofluoric acid solutions, where the harmonised acute classes count at any concentration) |
| 12 / 12 | A harmonised class of an ingredient reaches its limit and the SDS does not state that class (nickel, cobalt, cadmium and beryllium salts, crude oil, n-hexane) |
| 13 / 0 | Acute toxicity: with more than 10 % of the mixture unknown, Annex I 3.1.3.6.2.3 removes that share from the numerator, which raises the category |
| 4 / 11 | The SDS states eye or skin 2A or 2B; CLP has no such sub-category |
| 0 / 10 | No ingredient has that class in Annex VI (aspiration for base oils and crude oil, carcinogenicity and reproductive toxicity for lead and mercury salts) |
| 0 / 3 | The ingredient carries the class but below the limit, and the SDS classifies the mixture anyway |
| 1 / 1 | The ingredient is category 1 below the limit for mixture category 1, so the rule gives category 2 (beryllium nitrate 1 %, STOT RE) |
| 0 / 2 | Acute toxicity: 10 % methanol does not reach a category by the formula, the SDS keeps the ingredient's own category |
| 1 / 1 | The SDS's minimum concentrations add up to more than 100 % (SRM 3106) |

The specific concentration limits of Annex VI are applied where the entry states
them: they decide the skin and eye sub-category of 17 acid solutions and the
repeated-exposure class of the lead and mercury ones. Where such an ingredient is
taken out of the summation and nothing else carries the class, the result is held
rather than classified.

The held results are the point of the exercise: most ingredients of these
mixtures (metal nitrates, petroleum streams, pesticide standards) have no
harmonised entry, so a published list alone cannot classify them. `held` is
never read as "not classified".

### What this does not show

- No test data, bridging principle or expert judgement is applied, and these are
  the three things a real classification uses first.
- The ingredient classes come from one list for one jurisdiction. The
  US classification of the same product may rest on other sources.
- 220 other SDSs were not used, by the rule written beforehand: 79 state no GHS
  health classification, 59 list fewer than two components with a concentration,
  64 are gases, 7 list constituents of a component as well, 10 have no ingredient
  in Annex VI and 1 is one SDS for several solutions.

## Reproduce it

See [`scripts/checks/crosscheck_go_clp`](../scripts/checks/crosscheck_go_clp/README.md).
