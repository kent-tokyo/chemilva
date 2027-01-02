# chemilva-resolver

A library for resolving IUPAC chemical names to SMILES strings, IUPAC names, InChI identifiers, and molecular properties. The Rust equivalent of Java's [OPSIN](https://opsin.ch.cam.ac.uk/), with WebAssembly support.

## Why this library?

Converting an IUPAC name like `"2,4-pentanedione"` to its SMILES representation `"CC(=O)CC(=O)C"` sounds simple, but every existing solution comes with a significant trade-off:

| | [OPSIN](https://opsin.ch.cam.ac.uk/) | [RDKit](https://www.rdkit.org/) | [OpenBabel](https://openbabel.org/) | [CDK](https://cdk.github.io/) | [Indigo](https://lifescience.opensource.epam.com/indigo/) | [PubChem API](https://pubchem.ncbi.nlm.nih.gov/) | [PubChemPy](https://github.com/mcs07/PubChemPy) | [STOUT v2](https://github.com/Kohulan/STOUT) | [ChemCore](https://crates.io/crates/chemcore) | **Chemilva** |
|---|---|---|---|---|---|---|---|---|---|---|
| Language | Java | Python/C++ | C++ | Java | C++ | REST | Python | Python/ML | Rust | **Rust** |
| WASM | ✗ | △ | △ | ✗ | ✓ | ✗ | ✗ | ✗ | △ | **✓** |
| Offline | ✓ | ✓ | ✓ | ✓ | ✓ | ✗ | ✗ | △ | ✓ | **✓** |
| CJK names | ✗ | ✗ | ✗ | ✗ | ✗ | △ | ✗ | ✗ | ✗ | **✓** |
| IUPAC Parser | ✓ (best) | ✗ | ✗ | ✗ | ✗ | Lookup | ✗ | ✓ (neural) | ✗ | **✓** |
| Reverse (SMILES→IUPAC) | ✗ | △ | △ | ✗ | ✗ | △ | ✗ | ✓ (neural) | ✗ | **✓** |
| License | MIT | BSD-3 | GPL-2 | LGPL-2.1 | Apache-2 | Public domain | BSD | MIT | MIT | **MIT/Apache-2** |
| Notes | JVM required | ~50 MB; C++ toolchain; rdkit-js WASM is subset | C++ FFI; copyleft; WASM experimental | JVM; IUPAC parsing delegates to OPSIN | Official WASM (npm); structure ops only | Network-dependent; 67M+ compounds | Thin REST wrapper | GPU recommended; non-deterministic; model ~GB | Dormant since 2020; incomplete SMILES | Rust; bundled InChI C library (optional) |

△ = partial / experimental

**This library fills the gap**: a WASM-compatible, offline IUPAC↔SMILES engine with CJK support. It enables:

- **Browser-side chemistry** — ship a WASM module and resolve names client-side with zero server round-trips
- **Rust-native tooling** — integrate into CLI tools, database indexers (e.g. [Cheminee](https://github.com/rdkit/Cheminee)), or Axum services without pulling in a JVM or RDKit
- **Japanese/Chinese workflows** — normalize katakana and kanji chemical names in the same pipeline, without a separate preprocessing step
- **Lightweight embedding** — the `release` profile produces a small binary (`opt-level = "s"`, LTO enabled) suitable for edge deployments

## Features

- **Pure Rust** — no RDKit, no Boost. Only the opt-in `inchi` feature compiles C (the bundled IUPAC InChI library)
- **WASM-compatible** — compiles to `wasm32-unknown-unknown`
- **CJK support** — resolves Japanese katakana names (メタン, エタノール, …) and Chinese hanzi (甲烷, 乙醇, …)
- **Bidirectional**: IUPAC→SMILES (`resolve`) **and** SMILES→IUPAC (`smiles_to_iupac`)
- **Standard InChI/InChIKey** from names and SMILES (feature `inchi`), usable to look up PubChem, ChEMBL and other databases
- **Confidence score** — every result carries a `0.0–1.0` quality signal
- **Zero-copy normalization** — returns `Cow::Borrowed` when input needs no changes
- **JSON serialization** — `ResolveResult` implements `serde::Serialize`

## Quick Start

```rust
use chemilva_resolver::{resolve, smiles_to_iupac, smiles_to_inchi, smiles_to_inchikey};

// Systematic IUPAC name → SMILES
let r = resolve("propan-2-one").unwrap();
assert_eq!(r.smiles, "CC(=O)C");
assert_eq!(r.molecular_formula.as_deref(), Some("C3H6O"));
assert!((r.molecular_weight.unwrap() - 58.08).abs() < 0.01);
assert_eq!(r.confidence, 0.85);              // parsed by IUPAC engine
assert_eq!(r.inchi.as_deref(), Some("InChI=1S/C3H6O/c1-3(2)4/h1-2H3")); // feature `inchi`
assert_eq!(r.inchi_key.as_deref(), Some("CSCPPACGZOOCGX-UHFFFAOYSA-N"));

// Trivial name (dictionary)
let r = resolve("acetone").unwrap();
assert_eq!(r.smiles, "CC(=O)C");
assert_eq!(r.confidence, 0.95);              // canonical-name dict entry

// Japanese katakana
let r = resolve("メタン").unwrap();
assert_eq!(r.smiles, "C");
assert_eq!(r.confidence, 0.90);              // CJK input → normalized → dict

// SMILES → IUPAC name
assert_eq!(smiles_to_iupac("CCCCO").unwrap(), "butan-1-ol");
assert_eq!(smiles_to_iupac("CC=CC").unwrap(), "but-2-ene");

// InChI / InChIKey from SMILES (feature `inchi`)
let inchi = smiles_to_inchi("CCO").unwrap();
assert!(inchi.starts_with("InChI=1S/C2H6O/"));
let key = smiles_to_inchikey("CCO").unwrap();
assert_eq!(key.len(), 27);

// JSON output
let json = serde_json::to_string(&r).unwrap();
```

## Coverage

### Normalizer

| Input | Output |
|-------|--------|
| Fullwidth ASCII (`２－`) | Halfwidth (`2-`) |
| Katakana prolonged sound mark (`ー`) | Hyphen (`-`) |
| Greek letters (`α`, `β`, `γ`) | ASCII (`alpha`, `beta`, `gamma`) |
| Consecutive whitespace | Single space |
| `n-` prefix | Stripped (`n-butane` → `butane`) |

### Dictionary

| Type | Examples |
|------|---------|
| Trivial → IUPAC | acetone, acetic acid, glycerol, formaldehyde, propionic/butyric/valeric acid, … |
| Trivial → SMILES | water, benzene, toluene, ether, chloroform, aspirin, glucose, caffeine |
| iso/sec/tert aliases | isopropanol, isobutane, tert-butanol, neopentane, sec-butanol, … |
| Branched alkanes | isopentane, isohexane (+ IUPAC systematic aliases) |
| Lab abbreviations | MeOH, EtOH, DCM, DMSO, DMF, THF, MeCN (+ full names) |
| Halomethanes | chloromethane, bromomethane, iodomethane, dibromomethane, … |
| Common reagents | ethyl acetate, methyl acetate, MEK (+ full names) |
| Amines | methylamine, dimethylamine, trimethylamine, aniline, triethylamine, … |
| Phenols / aromatics | phenol, anisole, styrene, o/m/p-xylene, mesitylene, … |
| Cyclic compounds | cyclohexane, cyclohexanol, cyclohexanone, cyclopentane, cyclopropane, … |
| Nitro compounds | nitromethane, nitroethane, nitrobenzene |
| Katakana → IUPAC | メタン–デカン, エタノール, アセトン, ベンゼン, … |
| Hanzi → IUPAC/SMILES | 甲烷, 乙醇, 丙酮, 苯, 水, 氯仿, … |

### IUPAC Parser

**Chain stems:** methane–decane (C1–C10), undecane–icosane/eicosane (C11–C20)

**Suffixes:**

| Suffix | Functional group | Example |
|--------|-----------------|---------|
| `-ane` | alkane | ethane → `CC` |
| `-ene` | alkene | hex-1-ene → `C=CCCCC` |
| `-yne` | alkyne | but-2-yne → `CC#CC` |
| `-ol` / `-diol` | alcohol | propan-2-ol → `CC(C)O` |
| `-one` / `-dione` | ketone | propan-2-one → `CC(=O)C` |
| `-al` | aldehyde | pentanal → `CCCCC=O` |
| `-oic acid` / `-dioic acid` | carboxylic acid | ethanoic acid → `CC(=O)O` |
| `-amine` | amine | ethanamine → `CCN` |
| `-amide` | amide | ethanamide → `CC(=O)N` |
| `-thiol` | thiol | ethanethiol → `CCS` |
| `-nitrile` | nitrile | propanenitrile → `CCC#N` |

Multiplier prefixes `di-`, `tri-`, `tetra-` are supported for all suffixes.

**Substituents:**

| Substituent | Atom/group | Example |
|------------|-----------|---------|
| `chloro-`, `bromo-`, `fluoro-`, `iodo-` | halogens | 2-chlorobutane → `CC(CC)Cl` |
| `methyl-`, `ethyl-`, `propyl-`, `butyl-`, `pentyl-`, `hexyl-` | n-alkyl chains | 3-methylpentane → `CCC(C)CC` |
| `hydroxy-` | –OH | — |
| `oxo-` | =O | — |
| `amino-` | –NH₂ | 2-aminobutane → `CC(CC)N` |
| `mercapto-` | –SH | 3-mercaptopentane → `CCC(CC)S` |
| `cyano-` | –C≡N | 2-cyanopentane → `CC(C#N)CCC` |
| `acetyl-` | –C(=O)CH₃ | 3-acetylheptane → `CCC(C(=O)C)CCCC` |
| `formyl-` | –CHO | 3-formylpentane → `CCC(C=O)CC` |

Multiplier prefixes `di-`, `tri-`, `tetra-` are supported (e.g. `2,3-dichlorobutane` → `CC(C(C)Cl)Cl`).

### SMILES → IUPAC (`smiles_to_iupac`)

Reverse conversion for straight-chain acyclic molecules. Supports the same functional groups as the IUPAC parser. Branched chains and cyclic/aromatic SMILES return an error.

```rust
smiles_to_iupac("CCCCO")  // → "butan-1-ol"
smiles_to_iupac("CC=O")   // → "ethanal"
smiles_to_iupac("CC#CC")  // → "but-2-yne"
smiles_to_iupac("CC(C)CC") // → Err (branched)
```

### InChI / InChIKey

```rust
smiles_to_inchi("CCO")    // → "InChI=1S/C2H6O/c1-2-3/h3H,2H2,1H3"
smiles_to_inchikey("CCO") // → "LFQSCWFLJHTTHZ-UHFFFAOYSA-N"
```

The values are the IUPAC standard ones, generated by the InChI 1.07.5 library that [`chematic-inchi`](https://crates.io/crates/chematic-inchi) bundles. Rings, aromatic atoms, charges and stereochemistry in the SMILES are supported.

They need the `inchi` feature, which is off by default because it compiles C: it needs a C compiler (clang for `wasm32-unknown-unknown`). Without it, `resolve` returns `None` for both fields, and these two functions are not available.

### Output

```rust
pub struct ResolveResult {
    pub smiles: String,
    pub canonical_name: String,
    pub source: ResolveSource,             // Dictionary | Parser
    pub molecular_formula: Option<String>, // Hill notation, e.g. "C2H6O"
    pub molecular_weight: Option<f64>,     // g/mol
    pub confidence: f64,                   // 0.0..=1.0
    pub inchi: Option<String>,             // standard InChI
    pub inchi_key: Option<String>,         // standard InChIKey
}
```

`molecular_formula` and `molecular_weight` are `None` when resolved via `DirectSmiles` (e.g. benzene, where no molecular graph is built).

### Confidence scores

| Scenario | Score |
|----------|-------|
| Exact DirectSmiles dict match | `1.00` |
| Exact CanonicalName dict match | `0.95` |
| Dict match after normalization (CJK, Greek, …) | `0.90` |
| IUPAC systematic-name parser | `0.85` |

## Installation

Depend on the repository:

```toml
[dependencies]
chemilva-resolver = { git = "https://github.com/kent-tokyo/chemilva" }
# With standard InChI, which needs a C compiler:
# chemilva-resolver = { git = "https://github.com/kent-tokyo/chemilva", features = ["inchi"] }

# for JSON output
serde_json = "1"
```

## Building & Testing

```bash
# run all tests
cargo test

# doctests only
cargo test --doc

# verify WASM build
rustup target add wasm32-unknown-unknown
cargo build --features wasm --target wasm32-unknown-unknown

# benchmarks
cargo bench
```

## WASM Usage

```javascript
import init, { resolve_to_smiles, resolve_full, normalize_name } from './chemilva_resolver.js';

await init();
console.log(resolve_to_smiles("propan-2-one")); // "CC(=O)C"
console.log(normalize_name("α-D-glucose"));     // "alpha-d-glucose"

// Full result as JSON string
const json = resolve_full("ethanol");
// '{"smiles":"CCO","canonical_name":"ethanol","source":"Dictionary",
//   "molecular_formula":"C2H6O","molecular_weight":46.069,
//   "confidence":0.95,"inchi":"InChI=1S/C2H6O/...","inchi_key":"..."}'
```

## CLI Usage

```bash
cargo install --git https://github.com/kent-tokyo/chemilva chemilva-resolver --features inchi

chem resolve ethanol
# {
#   "smiles": "CCO",
#   "canonical_name": "ethanol",
#   "source": "Dictionary",
#   "molecular_formula": "C2H6O",
#   "molecular_weight": 46.069,
#   "confidence": 0.95,
#   "inchi": "InChI=1S/C2H6O/c1-2-3/h3H,2H2,1H3",
#   "inchi_key": "LFQSCWFLJHTTHZ-UHFFFAOYSA-N"
# }

chem resolve --smiles "propan-2-one"
# CC(=O)C
```

## Known Limitations

- The parser handles cyclic compounds only in the `cyclo-` form; aromatic names are dictionary lookup only
- Stereochemistry (R/S, E/Z) is not supported
- `smiles_to_iupac` supports straight-chain molecules only (branched → error)
- `smiles_to_iupac` returns an error for ions, radicals, isotopes and stereochemistry

## Roadmap

- [x] Branched alkyl substituents (isopropyl, tert-butyl, …)
- [x] `cyclo-` prefix (cyclic compounds)
- [x] CLI binary (`chem resolve "ethanol"`)
- [x] Chinese/kanji chemical name dictionary
- [x] Canonical SMILES (subtree-signature DFS ordering)
- [x] Python bindings (PyO3 / Maturin)
- [x] Confidence score in `ResolveResult`
- [x] SMILES → IUPAC reverse conversion (`smiles_to_iupac`)
- [x] InChI / InChIKey generation (`smiles_to_inchi`, `smiles_to_inchikey`)
- [x] Comprehensive API documentation + doctests
- [ ] Branched chain support for `smiles_to_iupac`
- [ ] Stereochemistry (R/S, E/Z)
- [ ] Large-scale synonym dictionary (PubChem/ChEBI via `phf_codegen`)

## License

MIT OR Apache-2.0
