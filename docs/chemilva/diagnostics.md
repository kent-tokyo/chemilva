# Detailed SDS diagnostics

`Document::validate_detailed()`, `chemilva sds FILE --detailed` and
`chemilva.sds.validate_detailed()`. `validate()` and schema version 1 are
unchanged.

Areas: `structure`, `identity`, `composition`, `properties`, `ghs`,
`regulatory`. Outcomes: `passed`, `needs_review`, `failed`, `not_evaluated`.

- Any failed area makes the document `failed`.
- `passed` needs every area evaluated and clean. It means the consistency checks
  passed, nothing more: `external_verification` is always `not_performed`.
- `not_evaluated` overall only if no area had anything to check.
- Anything else is `needs_review`.

Reasons for `not_evaluated`: `no_identifier`, `no_property_values`,
`no_ghs_evidence`, `no_regulatory_claims`, `declared_not_applicable`.

Each finding has `area`, a stable `code`, `path`, `level`
(`error`, `warning`, `info`), `message` and the `references` cited at that path.

CLI exit status: 0 passed, 1 failed, 2 argument or input error (including
unparsable JSON and a tenth significant decimal), 3 needs review or not
evaluated. `chematic sds` and `chemilva sds` without `--detailed` keep 0 and 2.

## Checks across sections

These are warnings. Nothing is added to the document, and a value that cannot be
read is skipped.

| Code | Meaning |
|---|---|
| `statement_missing`, `statement_category_mismatch` | Hazard statement codes disagree with the declared category |
| `signal_word_mismatch`, `pictogram_missing` | Signal word or pictogram disagrees with the declared category |
| `flash_point_classification`, `boiling_point_classification` | Against the flammable liquid category |
| `ph_classification` | pH of 2 or less, or 11.5 or more, without skin or eye category 1 |
| `viscosity_classification` | Aspiration category 1 above 20.5 mm²/s at 40 °C |
| `ld50_classification` | Oral or dermal LD50 (mg/kg) against acute toxicity |
| `aquatic_classification` | Fish, crustacea or algae values (mg/L) against aquatic acute |

Label elements and boundaries follow Regulation (EC) No 1272/2008 Annex I
(2008 text); categories it does not adopt follow UN GHS. National adoptions may
differ.

## Where the detailed result differs from `validate()`

| Case | `validate()` | Detailed |
|---|---|---|
| `complete: true`, no component | inconsistent, error `empty_composition` | failed, `empty_complete_composition` |
| `complete: false`, no component | consistent | needs_review, `composition_not_disclosed` |
| Lower bounds sum to 100.000000001 | consistent (float tolerance) | failed, `composition_total_over` (exact decimals) |
| Mixed bases | warning `composition_basis` | needs_review, `composition_total_not_evaluated` |
| Component without CAS but with a note | no issue | needs_review, `identity_not_disclosed` |
| Same classification written with full-width digits | warning `ghs_conflict` | info `ghs_notation_variant` |
| Same wording, `classified_in` present on one only | no issue | needs_review, `ghs_condition_missing` |
| Source states no comparable classification | no issue | needs_review, `ghs_not_comparable` |
| Claim that is itself `needs_review` | no issue | needs_review, `regulatory_claim_unresolved` |
| Missing, duplicate or unordered section | `section_sequence` | also `section_missing`, `section_duplicate`, `section_order` |

GHS wording counts as equivalent only when it is identical after trimming and
folding full-width digits. No dictionary or threshold was added.
