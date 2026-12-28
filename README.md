# Chemilva

[![CI](https://github.com/kent-tokyo/chemilva/actions/workflows/ci.yml/badge.svg)](https://github.com/kent-tokyo/chemilva/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/kent-tokyo/chemilva/branch/master/graph/badge.svg)](https://app.codecov.io/github/kent-tokyo/chemilva)
[![crates.io](https://img.shields.io/crates/v/chemilva.svg)](https://crates.io/crates/chemilva)
[![docs.rs](https://docs.rs/chemilva/badge.svg)](https://docs.rs/chemilva)

**English** | [日本語](README_ja.md) | [中文](README_zh.md)

Chemilva checks chemical regulation, SDS, GHS and mixture information offline, in Rust, Python and on the command line. Every answer carries its source, its basis date and what is still unconfirmed. It does not certify legal compliance.

## Quick start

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

```bash
cargo install chemilva-cli
chemilva regulatory --cas 71-43-2 --as-of 2026-12-27
```

The command prints JSON with the matching list entries, their legal designations and the source. The code to look up GHS classifications, validate SDS documents and evaluate mixtures is in [the documentation](docs/chemilva/README.md).

Python 3.9 or later:

```bash
pip install chemilva
```

```python
from chemilva import regulatory

assert regulatory.lookup(cas="71-43-2", as_of="2026-12-27").status == "needs_review"
```

The published version is 0.1.0. This repository's documents also describe features that are not released yet, listed under [Unreleased](CHANGELOG.md#unreleased).

## What it does

| Area | What you get | Crate |
|---|---|---|
| Regulation | Japanese lists (PRTR/SDS, ISHL, CSCL, PDSCL) bundled with sources and effective dates; EU, US, CN and KR sources through local import | [`chemilva-regulatory`](crates/chemilva-regulatory/README.md) |
| Mixtures | Concentration thresholds, group sums and exemptions from sourced rules | [`chemilva-regulatory`](crates/chemilva-regulatory/README.md) |
| GHS | Published classifications and label evidence, compared by source | [`chemilva-ghs`](crates/chemilva-ghs/README.md) |
| SDS | Structured 16-section JSON and consistency checks | [`chemilva-sds`](crates/chemilva-sds/README.md) |
| Japanese MHLW-format SDS | Generate, convert, validate and render (opt-in; conversion uses an LLM you choose) | [`chemilva-mhlw`](crates/chemilva-mhlw/README.md) |
| Name resolution | IUPAC, Japanese and Chinese names ↔ SMILES (not on crates.io yet) | [`chemilva-resolver`](crates/chemilva-resolver/README.md) |

`chemilva` re-exports the regulation, GHS and SDS crates. `chemilva-mhlw`, `chemilva-resolver`, the [command line](crates/chemilva-cli/README.md) and the [Python package](crates/chemilva-py/README.md) are separate.

## Documentation

- [Overview and examples](docs/chemilva/README.md)
- [Bundled data, sources and terms](docs/chemilva/data-sources.md)
- [Moving from chematic](docs/chemilva/migration.md) or [from sdsforge](docs/chemilva/sdsforge.md)
- [Changelog](CHANGELOG.md)

Molecular structure and property calculation are in [chematic](https://github.com/kent-tokyo/chematic).

## License

MIT OR Apache-2.0. Bundled public data has its own terms: see [third-party notices](THIRD_PARTY_NOTICES.md).
