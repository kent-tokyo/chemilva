# chemilva-cli

The `chemilva` command line: offline checks of safety data sheets (SDS), GHS
classifications, chemical regulation, mixtures, dangerous goods and HS codes.
Output is JSON with sources and dates. It does not certify legal compliance.

```sh
cargo install chemilva-cli
chemilva regulatory --cas 71-43-2 --as-of 2026-12-27
chemilva hs search methanol --as-of 2026-12-28
cargo install chemilva-cli --features mhlw  # adds `chemilva mhlw`
```

Subcommands: `sds`, `ghs`, `statement`, `classify`, `transport`, `regulatory`,
`mixture` and `hs`. The `mhlw` feature needs Rust 1.95; the rest needs 1.88.

## Guides

- [Look up Japanese chemical regulations by CAS number](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/japan-chemical-regulation-by-cas.md)
- [GHS classification of mixtures (CLP and JIS)](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/ghs-mixture-classification.md)
- [Validate a safety data sheet (SDS) as JSON](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/validate-sds-json.md)
- [Dangerous goods: Fire Service Act and US 49 CFR](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/dangerous-goods-transport.md)
- [HS code search for chemicals](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/hs-code-search.md)

[Full documentation](https://github.com/kent-tokyo/chemilva/blob/master/docs/chemilva/README.md) | [日本語ガイド](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/README_ja.md)

Also available: [Rust](https://crates.io/crates/chemilva), [command line](https://crates.io/crates/chemilva-cli), [Python](https://pypi.org/project/chemilva/) and [JavaScript](https://www.npmjs.com/package/@kent-tokyo/chemilva).
