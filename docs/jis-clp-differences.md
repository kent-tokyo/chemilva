# JIS and CLP rule books: where the results differ

**English** | [日本語](jis-clp-differences_ja.md)

The differences between `--rule-book clp` and `--rule-book jis` in
`chemilva-classify`. This describes what the engine implements, not every
difference between JIS Z 7252 and the CLP Regulation.

| Subject | `clp` | `jis` |
|---|---|---|
| Acute toxicity, ingredient in category 5 | No category 5: it adds nothing without an ATE | Counts with the category 5 conversion value |
| Acute toxicity, ingredient "not classified" without an ATE | Adds nothing | Counts with the category 5 conversion value |
| Aquatic acute | Category 1 only | Categories 1, 2 and 3 by weighted summation |
| Lactation, ozone layer, endocrine disruption, PBT/vPvB, PMT/vPvM | Evaluated when an ingredient states them | Not evaluated; listed in `not_evaluated` |

So the same mixture can have a more severe acute toxicity category under `jis`,
or an aquatic acute category 2 or 3 where `clp` gives `not_classified`.

The generic concentration limits for sensitisers, mutagens, carcinogens,
reproductive toxicants and specific target organ toxicity are the same in both,
as are the skin corrosion sub-categories. Sources are listed in
[`chemilva-classify`](../crates/chemilva-classify/README.md).
