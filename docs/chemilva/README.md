# Chemilva

Chemilva (ケミルヴァ) checks SDS, GHS, chemical regulation and mixture
information: consistency, sources, basis dates, conditions and what is still
unconfirmed. It does not guarantee legal compliance or write SDS text. With
`chemilva-classify` it calculates a mixture classification from published
ingredient categories by the CLP calculation rules; that is not a classification
decision (no test data on the mixture, bridging or expert judgement), and data
that are missing give `undetermined`. Missing evidence is reported as
unconfirmed. All standard checks run offline; the opt-in `mhlw` commands that
use an LLM or PubChem are listed in [Moving from sdsforge](sdsforge.md).

Task-by-task [guides](../guides/README.md) ([日本語](../guides/README_ja.md)).

## Install

The current version is 0.14.0.

```bash
cargo add chemilva          # Rust 1.88 or later
cargo install chemilva-cli  # the `chemilva` command
pip install chemilva        # Python 3.9 or later, includes `chemilva.mhlw`
npm install @kent-tokyo/chemilva
```

`cargo install chemilva-cli --features mhlw` adds the `chemilva mhlw` commands
(Rust 1.95 or later).

## Crates

| Crate | Owns |
|---|---|
| `chemilva-core` | `Date`, `Source`, `Identifier`, `Percent`, `Error` |
| `chemilva-regulatory` | lists, laws, screening, mixture evaluation, rule data |
| `chemilva-ghs` | published classifications and label evidence (no regulatory engine) |
| `chemilva-classify` | rule-based GHS classification of a mixture from ingredient categories (facade feature `classify`, not a default) |
| `chemilva-transport` | dangerous goods: Japan Fire Service Act road loads, Japan's sea and air lists, US 49 CFR UN numbers, packing groups and highway, vessel and aircraft segregation (facade feature `transport`, not a default) |
| `chemilva-sds` | document model, validation, mixture export |
| `chemilva-mhlw` | MHLW-format SDS generation, conversion and rendering (from sdsforge; opt-in) |
| `chemilva-hs` | HS and Japanese statistical code tables for chapters 28, 29 and 38 (facade feature `hs`, not a default) |
| `chemilva` | re-exports of the above |
| `chemilva-cli` | the `chemilva` command |
| `chemilva-resolver` | IUPAC and CJK name ↔ SMILES resolution (independent of the crates above) |
| `chemilva-py` | the `chemilva` Python package (`chemilva-pybind`: shared bindings) |
| `chemilva-wasm` | the `@kent-tokyo/chemilva` JavaScript package |

Except `chemilva-mhlw` and `chemilva-resolver`, they depend on `chematic-resolver` for CAS and name normalization and on
no molecular computation crate.

## Command line

```bash
cargo run -p chemilva-cli -- sds tests/chemilva/inputs/synthetic-sds.json
```

```bash
cargo run -p chemilva-cli -- sds tests/chemilva/inputs/synthetic-sds.json --detailed
```

```bash
cargo run -p chemilva-cli -- ghs --catalog tests/chemilva/inputs/synthetic-catalog.json --cas 9999999-99-5 --jurisdiction TEST --as-of 2026-12-27
```

```bash
cargo run -p chemilva-cli -- classify tests/chemilva/inputs/synthetic-classify.json
cargo run -p chemilva-cli -- transport tests/chemilva/inputs/synthetic-transport.json
```

The synthetic mixture shows each kind of verdict: `classified`, `undetermined`
because a concentration range straddles a limit (`straddles`) and because an
ingredient has no classification for an endpoint (`unknown_components`). See
[the crate README](../../crates/chemilva-classify/README.md) for the rules and
what is not evaluated.

```bash
cargo run -p chemilva-cli -- regulatory --cas 71-43-2 --as-of 2026-12-27
```

```bash
cargo run -p chemilva-cli -- mixture tests/chemilva/inputs/synthetic-mixture.json --rules tests/chemilva/inputs/synthetic-rules.json --as-of 2026-12-27
```

The `--detailed` example exits with status 3: the synthetic document has no
regulatory claim, so not every area could be evaluated.

```bash
cargo run -p chemilva-cli -- hs search methanol --as-of 2026-12-28
```

See [the crate README](../../crates/chemilva-hs/README.md) for what a result means.

## Python

```python
import json
from pathlib import Path
from chemilva import classify, evaluate_mixture, ghs, regulatory, sds

inputs = Path("tests/chemilva/inputs")
document = (inputs / "synthetic-sds.json").read_text(encoding="utf-8")
assert sds.validate(document).consistent
assert sds.validate_detailed(document)["outcome"] == "needs_review"
catalog = ghs.Catalog((inputs / "synthetic-catalog.json").read_text(encoding="utf-8"))
assert catalog.lookup(cas="9999999-99-5", jurisdiction="TEST", as_of="2026-12-27").state == "found"
assert regulatory.lookup(cas="71-43-2", as_of="2026-12-27").status == "needs_review"
report = classify.classify(json.loads((inputs / "synthetic-classify.json").read_text(encoding="utf-8")))
assert report["requires_testing"]  # physical hazards need tests
mixture = (inputs / "synthetic-mixture.json").read_text(encoding="utf-8")
rules = (inputs / "synthetic-rules.json").read_text(encoding="utf-8")
assert evaluate_mixture(mixture, as_of="2026-12-27", rules=rules)["assessments"][0]["status"] == "applicable"
```

## JavaScript

[The package README](../../crates/chemilva-wasm/README.md) has the examples,
the build command and the list of functions.

## More

- [Migration from chematic](migration.md)
- [Moving from sdsforge](sdsforge.md)
- [Detailed SDS diagnostics](diagnostics.md)
- [Data sources](data-sources.md)
- [Release procedure](release.md)

## Not verified

- A real LLM provider, PubChem and URL input. The provider and model defaults of
  `chemilva mhlw` are those of sdsforge at `8c4d441` and were not checked against
  current provider documentation.

## Next version candidates

- Per-item verification status, normalized GHS comparison, units and version
  diff; structured sections 1, 2, 3, 14 and 15 with contradiction detection;
  CAS, name and structure matching, list matching and list-revision impact;
  MHLW JSON read and write.
- Re-evaluation across data versions, multilingual identification, PDF/Excel
  import into the `chemilva-sds` model.
