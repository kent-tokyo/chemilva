# Chemilva

[![CI](https://github.com/kent-tokyo/chemilva/actions/workflows/ci.yml/badge.svg)](https://github.com/kent-tokyo/chemilva/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/kent-tokyo/chemilva/branch/master/graph/badge.svg)](https://app.codecov.io/github/kent-tokyo/chemilva)
[![crates.io](https://img.shields.io/crates/v/chemilva.svg)](https://crates.io/crates/chemilva)
[![docs.rs](https://docs.rs/chemilva/badge.svg)](https://docs.rs/chemilva)
[![Ask DeepWiki](https://img.shields.io/badge/Ask-DeepWiki-blue.svg)](https://deepwiki.com/kent-tokyo/chemilva)

**English** | [日本語](README_ja.md) | [中文](README_zh.md)

Chemilva is an open source library and command line tool, written in Rust, that checks safety data sheets (SDS), GHS classifications, chemical regulation and mixtures offline, for Rust, Python and JavaScript. Every answer carries its source, its basis date and what is still unconfirmed. It does not certify legal compliance.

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

The current version is 0.14.0. Changes are listed in the [changelog](CHANGELOG.md).

## Use it from an AI assistant

The Python package includes an MCP server, `uvx --from chemilva chemilva-mcp`. See [the package README](crates/chemilva-py/README.md#mcp-server). Guides and online tools are at [chemilva.com](https://chemilva.com).

## What it does

| Area | What you get | Crate |
|---|---|---|
| Regulation | Japanese lists (PRTR/SDS, ISHL, CSCL, PDSCL) bundled with sources and effective dates; EU, US, CN and KR sources through local import | [`chemilva-regulatory`](crates/chemilva-regulatory/README.md) |
| Mixtures | Concentration thresholds, group sums and exemptions from sourced rules | [`chemilva-regulatory`](crates/chemilva-regulatory/README.md) |
| GHS | Published classifications and label evidence, compared by source | [`chemilva-ghs`](crates/chemilva-ghs/README.md) |
| GHS classification | Mixture classification from ingredient categories by the CLP calculation rules; missing data give `undetermined`, never "not classified" (not a classification decision) | [`chemilva-classify`](crates/chemilva-classify/README.md) |
| Road transport (Japan) | Fire Service Act dangerous goods: multiple of the designated quantity, hazard grade, container cautions, mixed loading (not a compliance decision) | [`chemilva-transport`](crates/chemilva-transport/README.md) |
| SDS | Structured 16-section JSON and consistency checks | [`chemilva-sds`](crates/chemilva-sds/README.md) |
| Japanese MHLW-format SDS | Generate, convert, validate and render (opt-in; conversion uses an LLM you choose) | [`chemilva-mhlw`](crates/chemilva-mhlw/README.md) |
| HS codes | HS chapters 28, 29 and 38 with Japan's statistical codes: lookup, search and candidates for review (opt-in) | [`chemilva-hs`](crates/chemilva-hs/README.md) |
| Name resolution | IUPAC, Japanese and Chinese names ↔ SMILES (not on crates.io yet) | [`chemilva-resolver`](crates/chemilva-resolver/README.md) |

`chemilva` re-exports the regulation, GHS, SDS and (features `classify`, `transport`, `hs`) classification, transport and HS crates. `chemilva-mhlw`, `chemilva-resolver`, the [command line](crates/chemilva-cli/README.md), the [Python package](crates/chemilva-py/README.md) and the [JavaScript package](crates/chemilva-wasm/README.md) are separate.

## Pure Rust

The `chemilva` crate with all its features, the command line as `cargo install` builds it and the JavaScript package compile no C or C++ and run no external programs. The lookups and checks above, including the chemistry, are Rust code.

The separate and opt-in parts still have exceptions:

| Part | What is not Rust |
|---|---|
| MHLW-format SDS (feature `mhlw`, included in the Python package on PyPI) | [`ring`](https://crates.io/crates/ring) for HTTPS contains C and assembly. Scanned PDFs need the `pdftoppm` command, and `pdftotext` and `tesseract` are used when installed. `chemilva mhlw eval-corpus` runs a Python script |
| `chemilva-resolver` | The default feature `inchi` compiles the IUPAC InChI C library. Without it the crate is pure Rust |

## Documentation

- [Guides](docs/guides/README.md): look up regulations by CAS number, classify a mixture, validate an SDS, check dangerous goods, search HS codes
- [Overview and examples](docs/chemilva/README.md)
- [Bundled data, sources and terms](docs/chemilva/data-sources.md)
- [Moving from chematic](docs/chemilva/migration.md) or [from sdsforge](docs/chemilva/sdsforge.md)
- [Changelog](CHANGELOG.md)

Molecular structure and property calculation are in [chematic](https://github.com/kent-tokyo/chematic).

## License

MIT OR Apache-2.0. Bundled public data has its own terms: see [third-party notices](THIRD_PARTY_NOTICES.md).
