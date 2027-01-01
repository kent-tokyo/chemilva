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
go-clp: 20,000 compositions, 260,000 classification comparisons. A determinate verdict must equal go-clp at every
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
- A set of 360 JIS Z 7252 cases ([`validation/jis-mixtures`](../validation/jis-mixtures/cases.json)),
  50 derived by hand and 310 built by `reference.py` from the tables of the ministry's document
  without calling the engine, is checked in `cargo test`. NITE-Gmiccs has **not** been compared: its results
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
| chemilva less severe | 1 | 27 |
| Held (`undetermined`) | 1,057 | 725 |
| Input refused | 1 | 1 |
| Differences without a reason | 0 | 0 |

A result is only worth as much as the share of cases it decides, so both figures
go together. *Decided* is a result that is not held, as a share of the 1,196
comparisons that were not refused; *same* is the share of the decided results that
equal the SDS.

| | strict | as listed |
|---|---|---|
| Decided, all 1,196 comparisons | 139 (11.6 %) | 471 (39.4 %) |
| Same, of the decided | 67.6 % | 87.3 % |
| Decided, the 273 where the SDS names a class | 99 (36.3 %) | 124 (45.4 %) |
| Same, of the decided | 91.9 % | 75.8 % |

The agreement is not an accuracy: the SDS names only the classes NIST reached, so a
class the classifier decides and the SDS does not name counts as "more severe".

### Why results are held

Each held result is given its cause, computed from the input.

| Count (strict, all 1,196 / the 273 where the SDS names a class) | Cause |
|---|---|
| 532 / 17 | An ingredient of the relevant share has no entry in Annex VI |
| 330 / 25 | An ingredient has an entry, but Annex VI states no class for this endpoint |
| 163 / 121 | The stated concentration ranges reach different results |
| 21 / 0 | STOT single category 3 (not evaluated) |
| 11 / 11 | Aspiration needs a kinematic viscosity, which the SDS does not state |

Where the SDS names the class, **the concentration ranges are the largest cause**
(121 of 174), not missing ingredient classes (42). The SDSs give commercial ranges
(`< 5`, `1 - 10`), and a result that differs inside the range is held; that is not a
gap a better database closes. `as listed` removes the second cause by assumption and
leaves the same other causes (532 / 17 without an entry).

### What would settle a result held by ranges

`chemilva classify --explain` (`classify_explained` in Rust, `classify(..., explain=True)`
in Python, `classify_mixture_explained_json` in JavaScript) adds a `resolution` to each
result held by `straddles`. Its `status` says which of these was found:

- `one_ingredient`: that concentration alone settles it, over every value of its range
  that can exist beside the others;
- `several_ingredients`: two or three together settle it (`proven: false` means every
  sampled value did, but not all values were shown to);
- `partly`: one ingredient settles it in part of its range; `open` says why not in the rest
  and which classification is needed;
- `more_than_three`, `missing_data` or `search_limit`.

It classifies again with ranges narrowed, so it repeats no rule. The results held by ranges
in `strict`, counted by `validation/nist-sds/compare.py`:

| | all 1,196 | the 273 where the SDS names a class |
|---|---|---|
| Held by ranges | 163 | 121 |
| One ingredient settles it | 41 | 34 |
| Two or three settle it, proven | 0 | 0 |
| Two or three settle it, sampled only | 3 | 1 |
| Settled in part of a range only | 90 | 59 |
| Share settled over the whole range | 27.0 % | 28.9 % |
| Share settled over the whole range or part of it | 82.2 % | 77.7 % |
| Search ended at its limit somewhere | 40 | 24 |

The last share is not a share of results that get decided: a `partly` result is decided only
if the concentration turns out to lie in the settling part. In 0.12.0 one ingredient settled
14 of the 121 (11.6 %); compositions that cannot add up to 100 % had been counted as open.
On this machine the median time for one NIST mixture is 2 ms without `--explain` and 8 ms
with it; the slowest with it took 1.2 s.

### The differences

Every difference has a reason computed from the input. Where the SDS names the
class, the reading of each is in
[`validation/nist-sds/less-severe.md`](../validation/nist-sds/less-severe.md).

| Count (strict / as listed) | Reason |
|---|---|
| 19 / 21 | Acute toxicity: the additivity formula over the categories of the ingredients reaches a category the SDS does not state (mostly nitric and hydrofluoric acid solutions, where the harmonised acute classes count at any concentration) |
| 12 / 12 | A harmonised class of an ingredient reaches its limit and the SDS does not state that class (nickel, cobalt, cadmium and beryllium salts, crude oil, n-hexane) |
| 13 / 0 | Acute toxicity: with more than 10 % of the mixture unknown, Annex I 3.1.3.6.2.3 removes that share from the numerator, which raises the category |
| 0 / 15 | No ingredient states that class (aspiration for base oils, carcinogenicity and reproductive toxicity for lead and mercury salts, eye and inhalation classes) |
| 0 / 9 | The ingredient carries the class but below the limit, and the SDS classifies the mixture anyway |
| 1 / 1 | The ingredient is category 1 below the limit for mixture category 1, so the rule gives category 2 (beryllium nitrate 1 %, STOT RE) |
| 0 / 2 | Acute toxicity: 10 % methanol does not reach a category by the formula, the SDS keeps the ingredient's own category |
| 1 / 1 | The SDS's minimum concentrations add up to more than 100 % (SRM 3106) |

Reading the differences one by one found a fault in the classifier: an ingredient
that states skin category 2 and no eye class was taken as knowing its eye class, so
four eye results were "not classified" instead of held. That is fixed; only a skin
corrosive is known to damage the eye. It shows in the table as `chemilva less severe`
falling from 5 to 1 in `strict`.

The specific concentration limits of Annex VI are applied where the entry states
them: they decide the skin and eye sub-category of 17 acid solutions and the
repeated-exposure class of the lead and mercury ones. Where such an ingredient is
taken out of the summation and nothing else carries the class, the result is held
rather than classified.

### With a second source of ingredient classes

63 of the 107 ingredients have no entry in Annex VI. The NITE integrated GHS
classification results (Japanese government classification, retrieved 2026-12-31)
have a record for 16 of those 63, and for 55 ingredients in all. Adding its classes
where Annex VI states none gives
[`validation/results/nist-sds-with-nite.json`](../validation/results/nist-sds-with-nite.json).
The NITE file is read from a local copy and is **not** stored in this repository;
only these totals are (how to reproduce: [`validation/nist-sds`](../validation/nist-sds/README.md)).

| | strict | strict + NITE | as listed | as listed + NITE |
|---|---|---|---|---|
| Decided, all 1,196 | 139 (11.6 %) | 329 (27.5 %) | 471 (39.4 %) | 526 (44.0 %) |
| Same, of the decided | 67.6 % | 56.2 % | 87.3 % | 72.2 % |
| Decided, the 273 where the SDS names a class | 99 (36.3 %) | 144 (52.7 %) | 124 (45.4 %) | 149 (54.6 %) |
| Same, of the decided | 91.9 % | 90.3 % | 75.8 % | 89.3 % |
| Same category | 94 | 185 | 411 | 380 |
| chemilva less severe | 1 | 3 | 27 | 9 |
| chemilva more severe | 44 | 141 | 33 | 137 |
| Held | 1,057 | 867 | 725 | 670 |

More ingredient data decides more results without making the classifier lenient:
`less severe` does not rise in `as listed` (27 to 9) and rises by two in `strict`
(1 to 3: nitric acid at 1 % and benzene at 1 %, both below the limits the rule
gives, where the SDS applies a pH rule or its own judgement). The share that equals
the SDS falls among all results because the extra data adds classes the SDS does not
name (97 more "chemilva more severe" in `strict`); where the SDS names the class it
stays about 90 %. Records of 3 CAS numbers conflict and are left out.

### What this does not show

- No test data, bridging principle or expert judgement is applied, and these are
  the three things a real classification uses first.
- The ingredient classes come from Annex VI (EU) and, in the last table, the NITE
  list (Japan). The US classification of the same product may rest on other sources.
- 220 other SDSs were not used, by the rule written beforehand: 79 state no GHS
  health classification, 59 list fewer than two components with a concentration,
  64 are gases, 7 list constituents of a component as well, 10 have no ingredient
  in Annex VI and 1 is one SDS for several solutions.
- No difference is attributed to the US and EU rule books themselves: every
  difference traces to the data or to an SDS judgement. Where the SDS states eye 2A
  or 2B (CLP has no sub-categories) that is not a difference of its own: the result
  only differs when the classifier finds no eye class at all.
- The comparison says nothing about NITE-Gmiccs, whose results need NITE's permission
  to be used.

## Reproduce it

See [`scripts/checks/crosscheck_go_clp`](../scripts/checks/crosscheck_go_clp/README.md).
