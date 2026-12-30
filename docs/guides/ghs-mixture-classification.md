# Calculate a GHS classification for a mixture

**English** | [日本語](ghs-mixture-classification_ja.md)

Classify a mixture from the published GHS categories and concentrations of its ingredients, using the calculation rules of CLP (Regulation (EC) No 1272/2008, Annex I) or JIS Z 7252. It runs offline.

Save this as `mix.json`:

```json
{"id": "cleaner", "complete": true, "components": [
  {"id": "solvent", "basis": "mass_percent", "concentration": {"min": "10", "max": "10"},
   "classifications": {"carcinogenicity": "Category 2"}},
  {"id": "water", "basis": "mass_percent", "concentration": {"min": "90", "max": "90"},
   "classifications": {"carcinogenicity": "Not classified"}}
]}
```

```bash
chemilva classify mix.json                  # CLP calculation rules
chemilva classify mix.json --rule-book jis  # JIS Z 7252:2019
```

`carcinogenicity` comes out as `classified`, category 2, with the rule (Annex I 3.6.3.1, Table 3.6.2), the cut-off and the ingredient that counted. Endpoints with no ingredient data are `undetermined` (`unknown_components`), never "not classified".

## Limits

This is **not** a classification decision. Tests on the mixture, bridging principles and expert judgement take precedence and are not applied; physical hazards are only listed in `requires_testing`. See [`chemilva-classify`](../../crates/chemilva-classify/README.md) for every rule covered.

Where the two rule books differ: [JIS and CLP](../jis-clp-differences.md).

How it compares with another implementation: [comparison results](../accuracy.md).

[All guides](README.md)
