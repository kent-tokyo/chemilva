# Look up Japanese chemical regulations by CAS number

**English** | [日本語](japan-chemical-regulation-by-cas_ja.md)

Check a CAS number against Japan's bundled lists (PRTR/SDS law, Industrial Safety and Health Act and more), offline. Each match carries its source, the date it applies and what was not evaluated.

## Command line

```bash
cargo install chemilva-cli
chemilva regulatory --cas 71-43-2 --as-of 2026-12-27
chemilva regulatory --cas 108-10-1 --law jp_ishl --as-of 2027-04-01 --lang ja
```

The first command checks the PRTR/SDS law (化管法) list; `--law` selects another list, such as `jp_ishl` (安衛法 label and SDS substances). The output is JSON. For benzene, `status` is `needs_review` and `matches` names the designation (specified class I, management number 400) with the NITE-CHRIP source.

## Python

```python
from chemilva import regulatory

assert regulatory.lookup(cas="71-43-2", as_of="2026-12-27").status == "needs_review"
```

## What the result means

A list match is **not** a finding that the law applies to your product. Concentration thresholds, exemptions and other conditions are not judged by a lookup; `reasons` says so. No match is not proof that a substance is unregulated. For mixtures with thresholds, see [`chemilva-regulatory`](../../crates/chemilva-regulatory/README.md#mixtures-and-reviewed-applicability-rules). Data and terms: [data sources](../chemilva/data-sources.md).

[All guides](README.md)
