# Where chemilva is less severe than the SDS

Each row below was re-derived from the ingredients that carry the class
([`differences.md`](differences.md) lists them with their maximum share) against the
limit table of the rule book, and classed as:

- **engine**: the classifier was wrong;
- **data**: no ingredient states the class in the source, so the result rests on
  the missing entry (in `as listed` it is the assumption "not classified");
- **judgement**: the rule is followed as written and the SDS goes further than
  the generic limit (mixture data, bridging or expert judgement we are not given).

The SDS follows the US rules and NIST's own reading; a difference is never read as
an error of either side without a reason from the input.

## `strict`: 5 before this change, 1 after

| SRM | Class | SDS | Reading |
|---|---|---|---|
| 1597a, 1839, 2269, 2270 | eye 2A/2B | chemilva "not classified" | **engine, fixed.** Toluene, hexane and the like state skin "category 2" and no eye class. The eye evaluation took a skin class of any kind as knowledge about the eye, so the unknown share was zero and the result was "not classified". Only a skin corrosive is known to damage the eye (Annex I 3.3.3.3.1 counts skin corrosives as eye category 1). A skin irritant or "not classified" says nothing, so these four are now held (`unknown_components`). They had been labelled "sub-category not in CLP", which named a difference in the rule book where the fault was in the classifier. |
| 3105a | STOT RE | SDS 1, chemilva 2 | **judgement.** Beryllium nitrate is category 1 at 1 %. Table 3.9.3 gives category 2 for a category 1 ingredient between 1 % and 10 %. Annex VI states no specific limit for it in the row read here. The SDS classifies the mixture as category 1. |

## `as listed`: 27 (the assumption "not classified" for a class Annex VI does not list)

| Count | Rows | Reading |
|---|---|---|
| 15 | **data.** 1597a, 1839, 2269, 2270, 2777 eye 2A/2B (5); 1597a, 2777 acute inhalation 4 (2); 2778 repr 2, 3076–3080 aspiration 1 (5), 3128 carc 1B, 3133 repr 1A (8) | No ingredient states the class in Annex VI (the base oils state no aspiration class, the solutions no carcinogenicity or reproductive class). The assumption makes the result "not classified"; the SDS classifies from sources the classifier is not given. |
| 9 | **judgement.** 1829, 1837 eye 2B (t-butanol 2 at 6 %); 2721, 2722, 2778, 2779 eye 2A/2B (benzene 2 at 2, 5, 1, 1.8 %); 2778 skin 2 (benzene 2 at 1 %); 2778 aspiration 1 (benzene 1 at 1 %); 3158 STOT RE 2 (thallium nitrate 2 at 1.3 %) | A category 2 ingredient needs 10 % (or 10 × corrosives + irritants ≥ 10), a category 1 aspiration ingredient 10 %; none reaches it. The SDS classifies anyway. |
| 2 | **judgement.** 1829, 1837 acute inhalation 4 | The additivity formula over the categories of methanol (3) and t-butanol (4) gives an ATE above the category 4 limit. The SDS states 4. |
| 1 | **judgement.** 3105a STOT RE 1 | As in the strict table. |

**Result:** one fault was in the classifier and is fixed (the four eye results, `strict`).
Every other difference follows from a missing class (15 of the 27 as listed) or from a
rule applied as written (12); none is a lenient result that the input does not explain.

## With the NITE classes added (`strict`): 1 → 3

| SRM | Class | Reading |
|---|---|---|
| 2778 skin 2 | benzene 2 at 1 % | **judgement.** Below the 10 % limit. |
| 3129a eye 1, skin 1B | nitric acid at 1 % | **judgement.** Annex VI gives nitric acid specific limits (skin corrosion 1A at 20 %, 1B at 5 %); below them the generic limits are replaced (Annex I 1.1.2.3) and nothing is reached. The SDS classifies an acid of pH ≤ 2 at 1 % as category 1, a rule the classifier cannot apply because no pH is stated. |
