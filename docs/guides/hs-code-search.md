# Search Japan's HS codes for chemicals

**English** | [日本語](hs-code-search_ja.md)

Search HS codes and Japan's nine-digit statistical codes for HS chapters 28, 29 and 38, in Japanese or English, offline.

```bash
chemilva hs search methanol --as-of 2026-12-28
chemilva hs search メタノール --as-of 2026-12-28
chemilva hs lookup 290511 --as-of 2026-12-28
```

`methanol` finds subheading 2905.11 and statistical code 290511000, with the parent headings. `lookup` shows one code and its ancestors. Add `--help` to see the other options; `chemilva hs suggest` proposes candidates from a JSON product description.

## Limits

This is not a classification. A candidate is not a ruling; ask customs for one. Other chapters return `out_of_scope`. See [`chemilva-hs`](../../crates/chemilva-hs/README.md) for data sources and measured accuracy.

[All guides](README.md)
