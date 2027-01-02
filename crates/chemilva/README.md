# chemilva

Chemilva is a Rust library for offline checks of safety data sheets (SDS), GHS
classifications, chemical regulation and mixtures. Results carry their source,
basis date and what is still unconfirmed. It does not certify legal compliance.

```bash
cargo add chemilva
```

```rust
use chemilva::regulatory::{Catalog, Identifier, Status};

let hit = Catalog::japan()?.lookup(
    &Identifier::Cas("71-43-2".into()), "JP", &"2026-12-27".parse()?,
)?;
assert_eq!(hit.status, Status::NeedsReview); // a list match is not a decision
```

## Features

`default` enables `sds`, which needs `ghs` and `regulatory`. `classify`
adds GHS classification of mixtures, `transport` dangerous goods checks and `hs`
HS code tables; `full` enables everything. Mixtures live in
`chemilva::regulatory::mixture`. Shared types are in `chemilva::core`.

## Pure Rust

With any of these features, the crate and its dependencies compile no C or C++
and run no external programs.

## Guides

- [Look up Japanese chemical regulations by CAS number](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/japan-chemical-regulation-by-cas.md)
- [GHS classification of mixtures (CLP and JIS)](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/ghs-mixture-classification.md)
- [Validate a safety data sheet (SDS) as JSON](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/validate-sds-json.md)
- [Dangerous goods: Fire Service Act and US 49 CFR](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/dangerous-goods-transport.md)
- [HS code search for chemicals](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/hs-code-search.md)

[Full documentation](https://github.com/kent-tokyo/chemilva/blob/master/docs/chemilva/README.md) | [日本語ガイド](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/README_ja.md)

Also available: [Rust](https://crates.io/crates/chemilva), [command line](https://crates.io/crates/chemilva-cli), [Python](https://pypi.org/project/chemilva/) and [JavaScript](https://www.npmjs.com/package/@kent-tokyo/chemilva).
