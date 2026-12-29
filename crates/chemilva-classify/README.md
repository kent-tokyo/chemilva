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
  possible" is *unknown*. It is never treated as "not hazardous". If 1 % or more
  could change the result, the verdict is `undetermined` (`unknown_components`).
- A concentration range that reaches different results at its ends is
  `undetermined` (`straddles`) and both results are returned.
- A needed input that is absent (physical state, viscosity, an M-factor) gives
  `undetermined` (`missing_input`).
- Physical hazards follow from tests; they are listed in `requires_testing`.
- Concentrations are exact decimals (`Percent`, nine fractional digits); limits
  compare as integers, so 0.1 + 0.2 reaches 0.3. Mole percent is refused. Only
  the acute toxicity estimate is a floating-point calculation.

## Rule sets

- `clp`: Regulation (EC) No 1272/2008, Annex I (consolidated 2025-09-01).
- `jis`: JIS Z 7252:2019, with every number checked against the NITE-Gmiccs
  classification logic Ver.2.0 (2022-03-31). The generic concentration limits for
  carcinogens, reproductive toxicity, STOT and sensitisers equal CLP's; the
  differences implemented are acute toxicity category 5 conversion values
  (a category 5 result is "not classified") and aquatic Acute 2 and 3 summation.
  Skin category 3 and aspiration category 2 are not adopted in Japan. The stricter
  0.1 % relevant-ingredient thresholds that NITE-Gmiccs applies to some endpoints
  are a system choice, not part of JIS, and are not used.

`complete: true` declares that the components are the whole mixture, so their
maximum concentrations must add up to at least 100 percent; otherwise the input
is refused.

Not evaluated: sub-categories of skin corrosion and sensitisers, the lactation
category, category 3 of target organ toxicity, ozone layer, PBT/vPvB/PMT/vPvM and
endocrine disruption.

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
