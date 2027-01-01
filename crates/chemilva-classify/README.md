# chemilva-classify

Rule-based GHS hazard classification of a **mixture** from the published
categories and concentrations of its ingredients. Offline, no network.

It applies the calculation rules of Regulation (EC) No 1272/2008, Annex I
(consolidated text of 2025-09-01): the additivity formula for acute toxicity,
summation for skin, eye and aquatic hazards, and the generic concentration
limits for sensitisation, CMR, target organ toxicity and aspiration. Every
result names the provision, the limits used and the ingredients that counted.

It is **not** a classification decision. Tests on the mixture, bridging
principles and expert judgement take precedence in a real classification and
are not applied here. Ingredient categories are taken as published; their
source and conditions are not checked. The result does not certify legal
compliance.

## What it does not guess

- An ingredient endpoint that is missing, unrecognised or "classification not
  possible" is *unknown*. It is never treated as "not hazardous". If enough of
  the mixture is unknown to change the result, the verdict is `undetermined`
  (`unknown_components`): 0.1 % for sensitisers, mutagens and carcinogens, 0.3 %
  for reproductive toxicants, otherwise 1 % (the lowest generic limit of the
  class, or the 1 % relevant-ingredient rule).
- A concentration range that reaches different results somewhere inside it is
  `undetermined` (`straddles`) and the mildest and the most severe result found
  are returned (`at_lower`, `at_upper`; not the results at the minimum and the
  maximum). Acute toxicity is not monotone in the concentrations, so its ranges
  are searched over the compositions that can exist (sum of at most 100 %, exactly
  100 % when complete) and the points where the unknown share is 10 %, up to 14
  ranged components; `search` in the outcome says how many were evaluated. See
  [docs/acute-ranges.md](../../docs/acute-ranges.md).
- `classify_explained` (CLI `classify --explain`) adds `resolution` to each result held
  by `straddles`: one ingredient, or two or three together, whose concentration settles
  it, or the part of one range where it does (`status`, `pivotal`, `sets`, `partial`).
  It classifies again with ranges narrowed and repeats no rule. A group marked
  `proven: false` settled it at every sampled value only.
- A needed input that is absent (physical state, viscosity, an M-factor) gives
  `undetermined` (`missing_input`).
- Physical hazards follow from tests; they are listed in `requires_testing`.
- Concentrations are exact decimals (`Percent`, nine fractional digits); limits
  compare as integers, so 0.1 + 0.2 reaches 0.3. Mole percent is refused. Only
  the acute toxicity estimate is a floating-point calculation.

## Published concentration limits of an ingredient

Where Annex VI states a **specific concentration limit** for an ingredient, it
replaces the generic limit of that category for that ingredient (Annex I
1.1.2.3). Give them per component:

```json
{"id": "sulphuric acid", "basis": "mass_percent",
 "concentration": {"min": "10", "max": "10"},
 "classifications": {"skin_corrosion_irritation": "Category 1A"},
 "specific_limits": {"skin_corrosion_irritation": [{"category": "1A", "min": "15"},
                                                   {"category": "2", "min": "5"}]}}
```

- A limit for a category the ingredient does not itself carry is a
  classification of its own, as Annex VI writes it for mixtures (lead compounds:
  Repr. 1A, and Repr. 2 at C ≥ 2.5 %).
- For a class decided by summation (skin, eye) or by the relevant-ingredient sum
  (aspiration), an ingredient whose own limits are published is evaluated against
  them and **does not enter the sums**; the outcome says so. Carrying the limit
  into the summation, as ECHA's guidance describes, is not implemented, so a
  mixture with a second corrosive ingredient can be under-classified by this
  engine; the outcome's limitations name the ingredient that left the sums.
- Aquatic classes take M-factors (`m_acute`, `m_chronic`), not concentration
  limits, and acute toxicity takes an ATE; a concentration limit given for one of
  those classes gives `undetermined` (`unsupported_input`) rather than a guess.

## Rule sets

- `clp`: Regulation (EC) No 1272/2008, Annex I (consolidated 2025-09-01).
- `jis`: JIS Z 7252:2019, with every number checked against the NITE-Gmiccs
  classification logic Ver.3.1 (2025-01). The generic concentration limits for
  carcinogens, reproductive toxicity, STOT and sensitisers equal CLP's; the
  differences implemented are acute toxicity category 5 conversion values
  (a category 5 result is "not classified") and aquatic Acute 2 and 3 summation.
  Skin category 3 and aspiration category 2 are not adopted in Japan. The stricter
  0.1 % relevant-ingredient thresholds that NITE-Gmiccs applies to some endpoints
  are a system choice, not part of JIS, and are not used.

`complete: true` declares that the components are the whole mixture, so their
maximum concentrations must add up to at least 100 percent; otherwise the input
is refused.

Also evaluated under the `clp` rule book (numbers checked against the
consolidated text): the lactation category (0.3 %), ozone layer
(Table 5.1, 0.1 %), endocrine disruption for human health and for the
environment (category 1 at 0.1 %, category 2 at 1 %), and PBT, vPvB, PMT and
vPvM (0.1 %, from 1 May 2026). These classes have no published ingredient data
in most inputs, so an outcome appears only when at least one ingredient states a
classification for it (`lactation`, `pbt`, `vpvb`, `pmt` and `vpvm` are stated as
`classified` or `not classified`); otherwise the class is listed in
`not_evaluated`. An ingredient without a statement of 0.1 % or more gives
`undetermined`. The `jis` book does not evaluate them.

Skin corrosion sub-categories 1A, 1B and 1C are derived under both books from
the cumulative sums of the note to the concentration table (a sub-category
needs its own cumulative sum of 5 %; an ingredient without sub-category makes
the mixture plain category 1). JIS Z 7252 carries the same note, as NITE-Gmiccs
logic Ver.3.1 quotes it.

Concentration limits are w/w for solids and liquids and v/v for gases, and
nothing is converted. Where components mix the two, or the kind does not fit the
stated physical state, every outcome is `undetermined` (`unsupported_input`).
With no state and only volume percent, the mixture is taken to be a gas and the
report says so.

Not evaluated: sensitiser sub-categories, category 3 of target organ toxicity
(a 20 % guide value that CLP leaves to expert judgement) and physical hazards.

## Rust

```rust
use chemilva_classify::{classify, Mixture, RuleBook, Verdict};
let mixture: Mixture = serde_json::from_str(r#"{
  "id": "demo", "complete": true,
  "components": [
    {"id": "a", "basis": "mass_percent", "concentration": {"min": "10", "max": "10"},
     "classifications": {"carcinogenicity": "Category 2"}},
    {"id": "water", "basis": "mass_percent", "concentration": {"min": "90", "max": "90"},
     "classifications": {"carcinogenicity": "Not classified"}}
  ]}"#)?;
let report = classify(&mixture, RuleBook::Clp)?;
let carc = report.outcomes.iter().find(|o| o.endpoint == "carcinogenicity").unwrap();
assert_eq!(carc.verdict, Verdict::Classified { category: "2".into() });
# Ok::<(), Box<dyn std::error::Error>>(())
```

`classify_json` takes and returns JSON with the same schema.

## Licence

MIT or Apache-2.0. The numeric limits are facts of the regulation; no text of
the regulation, JIS or guidance documents is included.
