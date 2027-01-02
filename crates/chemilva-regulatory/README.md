# chemilva-regulatory

Offline chemical regulatory **list screening**. The first edition covers
Japan's Chemical Release and Transfer Register / SDS law (化管法), using
the NITE-CHRIP list of confirmed substance associations. It does not determine
whether a product or business has a legal obligation.

## Rust

```rust
use chemilva_regulatory::{Catalog, Identifier, Status};

let catalog = Catalog::japan()?; // parsed/indexed once; no network code
let result = catalog.lookup(
    &Identifier::Cas("71-43-2".into()), "JP", &"2026-12-27".parse()?
)?;
assert_eq!(result.status, Status::NeedsReview);
assert_eq!(result.matches[0].designations[0].management_number, "400");
# Ok::<(), Box<dyn std::error::Error>>(())
```

The optional facade feature is `chemilva = "0.1"`, exposing `chemilva::regulatory`. No network feature is
enabled. The crate also compiles for `wasm32-unknown-unknown`;
the JavaScript package is `chemilva-wasm`.

## Python

```python
from chemilva import regulatory

result = regulatory.lookup(cas="71-43-2", jurisdiction="JP", as_of="2026-12-27")
print(result.cas)                         # 71-43-2
print(result.status)                      # needs_review
print(result.regulations[0]["category"])  # specified_class_i
print(result.sources[0]["sha256"])

results = regulatory.lookup_many(
    [{"cas": "71-43-2"}, {"name": "ベンゼン"}, {"cas": "invalid"}],
    as_of="2026-12-27",
)
assert isinstance(results[2], regulatory.LookupError)
```

`name` searches the Japanese source names and legal designation names.
`ベンゼン` has multiple candidates, including an isotopically labelled
substance; `result.cas` is `None` when the candidates do not have one common
CAS. All candidates remain in `result.matches`. Width, hyphen and whitespace
normalization reuse `chematic-resolver`; English aliases, CJK dictionary
identity inference, fuzzy names, salts and hydrates are not inferred. Resolve
identity separately and inspect ambiguity before using a CAS query.

## CLI

```sh
chemilva regulatory --cas 71-43-2 --as-of 2026-12-27
chemilva regulatory --name ベンゼン --as-of 2026-12-27
chemilva regulatory --input master.jsonl --as-of 2026-12-27 > screened.jsonl
```

Input JSONL contains one `{"cas":"71-43-2"}` or `{"name":"ベンゼン"}`
object per line. Output contains the physical `line` and either `result` or
`error`, preserving order and malformed records. Batch input streams with a
1 MiB line limit; single-query failures return a nonzero exit status.
Batch record failures are explicit in the output, and do not stop other rows.

## Labels in five languages

`--lang ja|en|zh-cn|zh-tw|ko` adds `labels` beside the status, reason and law
codes of a result; the codes do not change. In Rust use `Law::label`,
`Status::label` or `label(code, Lang::Ko)`, in Python `regulatory.label(code, "ko")`.
These are translations for reading, not official legal wording, and legal names
stay as the source publishes them.

```sh
chemilva regulatory --law jp_ishl --cas 71-43-2 --as-of 2026-12-28 --lang zh-cn
```

## Meaning and limits

| Status | Meaning |
|---|---|
| `needs_review` | At least one source-list association; product applicability is unresolved. |
| `insufficient_information` | No hit, unsupported jurisdiction, or date before this snapshot's period. |
| `applicable`, `not_applicable` | Available through reviewed mixture rules; never emitted by list screening. |

The NITE source explicitly warns that absence from the list does **not**
establish non-applicability. CAS is an index, not a legal-scope guarantee.
All reported categories, management numbers, ordinance numbers, legal names
and notes remain attached to their source substance. Groups, salts, hydrates,
isomers, element conversion, concentration thresholds, product exclusions,
aggregate concentrations and business-specific requirements need review.
No automatic GHS, toxicology, measured properties or predicted hazards are
created by this API. Category I/II is a legal designation, not GHS severity.

The bundled list edition is effective from **2023-04-01**, retrieved on
**2026-12-27**. `as_of` selects only this list edition's declared period; it
does not reconstruct what NITE knew on an earlier day or prove the complete
amendment history of an individual substance. Dates before 2023-04-01 return
`outside_snapshot_period` and nothing else. Dates after 2026-12-27 are answered
from this edition and also carry `outside_snapshot_period`: the list was not
verified for that day, so check the source for later amendments. There is no
implicit clock or automatic refresh. Archive and explicitly load older snapshots when needed:
`Catalog::from_json`, Python `Catalog(snapshot_json)`, CLI `--snapshot file`.
The v1 `Catalog` accepts only the JP 化管法 schema; the separate `Registry`
below uses a version 2 schema for additional regimes.

## Source, terms and reproducibility

Source: **NITE-CHRIP, 化管法対象物質リスト（確認済みCAS登録番号収載）**,
linked from https://www.nite.go.jp/chem/prtr/msds/msmate.html .
The list is based on the amendment promulgated 2021-10-20, effective
2023-04-01. The source workbook is retained in `data/` with SHA-256
`4068d8e568a6da3c7a9af35ad5821851298af6be105cfea65d011fbfa422ec8b`.
It contains **10,904 CHRIP substance rows**, not 10,904 distinct statutory
designations. Some rows have multiple designations or no confirmed CAS.

This is **edited by chematic, not created or endorsed by NITE**: rows are
converted to JSON, multiline designation columns aligned, identical
associations deduplicated and `-` CAS cells converted to null. The source
names and condition notes are retained. NITE's Excel terms permit copying,
commercial use and adaptation with source attribution and disclosure of edits;
they disclaim accuracy and liability. These data terms apply to the source
and derived data separately from the MIT/Apache code license. CAS RN is a
registered trademark of the American Chemical Society.

Each result includes snapshot ID, effective period, source URLs, retrieval
date, source hash, attribution, transformation and original workbook row.
The hash identifies the retrieved artifact; it is not a guarantee of legal
currency. The runtime validates the JSON schema, dates, identifiers and
provenance fields, but a caller-supplied snapshot is trusted local data, not
authenticated by NITE.

Maintainer update procedure (network access occurs only at the first step):

1. Manually download the Excel linked on the NITE page. Review its terms,
   source edition, applicable period and the relevant official amendment.
2. Save the original workbook as a new dated file; do not overwrite history.
3. Install `openpyxl==3.1.2` in a maintainer environment and run:

   ```sh
   python3 scripts/generators/import_jp_regulatory.py new.xlsx \
     --retrieved-on YYYY-MM-DD --output candidate.json \
     --previous crates/chemilva-regulatory/data/jp-kakanho.json
   ```

4. Review additions, removals, changed associations and dates. The importer
   rejects unfamiliar headers, categories, invalid CAS and misaligned
   multiline fields rather than guessing. A new legal edition requires a
   reviewed schema/importer change; changing only the retrieval date does not
   establish an amendment history.
5. Replace the bundled JSON only through a reviewed PR, retain the raw workbook,
   and update boundary/source tests. Verify regeneration against the archive.

Official legal and scope references:

- NITE source and Excel terms: https://www.nite.go.jp/chem/prtr/msds/msmate.html
- Enforcement Order: https://laws.e-gov.go.jp/law/412CO0000000138
- METI SDS Q&A: https://www.meti.go.jp/policy/chemical_management/law/qa/3.html

## Subsequent phases

The v1 catalog supplies the provenance foundation and Japanese 化管法 screen
(phases 1–2). The version 2 registry adds the Japanese law sources below
(phase 3). GHS, structured SDS I/O, mixture/scope rules and international
source adapters follow in the [acceptance ledger](../../docs/reference/regulatory-followups.md).
An SDS authoring/management application remains a separate project.

## Additional Japanese regimes (version 2)

`registry::Registry::japan()` / Python `regulatory.Registry()` indexes
official source editions for 安衛法 (`jp_ishl`), 毒劇法 (`jp_pdscl`) and
化審法 (`jp_cscl`). The v1 API and its source snapshot are unchanged.

Three ISHL obligations have lists of their own, beside `jp_ishl` (label and SDS
notification):

| Law key | List | Values kept |
|---|---|---|
| `jp_ishl_exposure_limit` | 濃度基準値 (concentration standards, from 2026-10-01) | `twa_limit_raw`, `stel_limit_raw` |
| `jp_ishl_carcinogen` | がん原性物質 (work records kept for 30 years, from 2026-04-01) | `carcinogenicity_category_raw` |
| `jp_ishl_skin` | 皮膚等障害化学物質 (impervious protective equipment, from 2026-04-01) | `cutoff_percent_raw` |

Each entry starts on its own date of application, including dates after the
retrieval. Queries before a list's start or after its last enacted date return
`outside_snapshot_period`. Values are kept as published; check the legal name
and notes, because a CAS number is only a reference.

```sh
chemilva regulatory --law jp_ishl_exposure_limit --cas 105-46-4 --as-of 2026-12-28
```

```python
from chemilva import regulatory

r = regulatory.screen(law="jp_ishl", cas="108-10-1", as_of="2027-04-01")
assert r.matches[0]["entry"]["codes"]["label_threshold_percent_raw"] == "0.1"
assert r.editions[0]["basis"] == "enacted_projection"

r = regulatory.screen(law="jp_pdscl", name="シアン化ナトリウム", as_of="2026-12-27")
assert any(m["entry"]["designation"] == "poison" for m in r.matches)
```

```sh
chemilva regulatory --law jp_cscl --name トリクロロエチレン --as-of 2026-12-27
chemilva regulatory --law jp_ishl --input master.jsonl --as-of 2027-04-01
```

Python `screen_many` retains per-record errors. A caller-held JSON **array**
of version 2 snapshots can be loaded with `Registry::from_json`, Python
`Registry(snapshots_json)` or CLI `--registry file --law ...`. The law selects
its jurisdiction; a conflicting explicit CLI jurisdiction is rejected.

- MHLW's 2026-06-05 workbook supplies current and enacted 2027/2028 ISHL
  label/SDS notification lists, representative CAS values, group child rows,
  condition notes and separate label/SDS threshold strings. Thresholds are
  source facts, not an automatic product determination. Changing one member
  of a shared statutory group preserves unchanged siblings.
- The poison act's schedules 1–3 and designation order's articles 1–3 retain
  subitem exclusions, paragraph context and the act's definition context.
  Statutory list membership is not a complete product-applicability decision.
- CSCL covers the enforcement order's class I/II specified-substance lists;
  it does **not** claim to be the existing-chemical inventory or all CSCL
  assessment/designation lists. Two real official editions, effective
  2026-06-17 and 2026-11-22, demonstrate amendment selection at the boundary.
- e-Gov statutory lists contain no CAS mapping. Names and exact statutory
  designation wording are searchable; guessed CAS aliases are never added.
  For example CAS-only CSCL queries can return insufficient information even
  when the corresponding statutory name is listed.

Each source record has an inclusive start and exclusive end. `inactive_matches`
retains matched future/expired editions. Overlapping sources and conflicts are
reported, not silently resolved by insertion order. The source edition's
effective start is not misrepresented as the original substance designation
date. A snapshot ID binds the original file hash **and** transformed content,
scope and coverage, so a changed transformation receives a different ID.

e-Gov sources are verified up to the retrieval date. A later date is still
answered from the newest archived edition, with `outside_snapshot_period` among
the reasons; a replaced edition is never used. The ISHL workbook
explicitly announces 2027/2028 changes: its separately labelled
`enacted_projection` covers the known timeline through 2028-04-01, not unknown
later amendments or a guarantee of future currency. Querying outside that
projection returns insufficient information. All list hits continue
to need review; four product-applicability statuses are not inferred from a
list hit or absence.

Source archives and normalized snapshots are retained in `data/registry/`.
`scripts/generators/import_regulatory_ishl.py` (openpyxl) and
`scripts/generators/import_regulatory_egov.py` (standard library) work on local
files only. The e-Gov importer accepts `--superseded-on` from the next official
edition. `scripts/checks/check_regulatory_sources.py` independently verifies
every archived source row/item and condition with ZIP/XML/JSON readers; CI
includes negative controls for lost conditions, thresholds and child rows.
MHLW and e-Gov permit attributed public-data reuse under their published terms:
https://www.mhlw.go.jp/chosakuken/index.html and https://laws.e-gov.go.jp/terms .
These data are edited by chematic, not endorsed by either publisher.

## Mixtures and reviewed applicability rules

`mixture::RuleSet` evaluates dated **supplied rules** over sourced composition,
identity relationships, group memberships, conversion factors and product facts.
`Applicable` / `NotApplicable` conclusions apply only to the specified rule and
reviewed inputs. They are not general legal clearance. List-screening APIs
retain their previous conservative behavior.

```rust
use chemilva_regulatory::mixture::{Mixture, RuleSet};
let rules = RuleSet::japan_prtr()?;
let input = Mixture::from_json(&std::fs::read_to_string("reviewed-mixture.json")?)?;
let report = rules.evaluate(&input, &"2026-12-27".parse()?)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

The bundled **649 JP PRTR/SDS product rules** are imported from archived e-Gov
Act Article 14 and enforcement-order Articles 4–6/appendices I–II, verified on
2026-12-27. There are 23 special class-I 0.1 mass-percent thresholds and 25
explicit equivalent-mass bases (including cyanide, not just metals); other
thresholds are 1 mass percent, inclusive. The rules cover SDS product screening,
not annual PRTR business/tonnage reporting or every duty under these laws.

All targets are explicit legal-group IDs `jp-prtr:appendix-1:<ordinance-number>`
or `jp-prtr:appendix-2:<ordinance-number>`; these are **ordinance numbers, not
NITE management numbers**. No CAS-to-group membership is inferred. A membership
assertion must already account for the full legal wording, forms, solubility
and exclusions in that designation. Components outside a group require explicit
negative membership evidence; lack of evidence stays unknown.

Required fact: `sds_business_transfer`, covering the reviewed applicability of
the business-to-business SDS transfer context. Exempting facts (any yes excludes
that rule): `solid_nonpowder_through_handling`, `designated_substance_sealed`,
`general_consumer_product`, `recycled_resource`. These labels represent the
full legal conditions preserved in rule notes, not simplistic product guesses.
Each yes/no/unknown assertion requires a source and locator. Facts and composition
are asserted for `Mixture.as_of` only; another query date stays insufficient.

For a date after the rules were last verified, the concentrations are still
calculated and `outside_verified_rule_period` is reported, but no conclusion is
stated: `applicable` becomes `needs_review`, and `not_applicable` becomes
`insufficient_information`.

A weekly workflow compares the bundled sources with what the publishers publish
(`scripts/checks/check_regulatory_currency.py`). It fails when a source has
changed, or 7 days before the last verification is 90 days old.

Concentrations are exact decimal **strings** in percent, with up to nine
fractional digits. `"0.1"` means 0.1 percent, never fraction 0.1 or 0.1 ppm.
Mass, volume and mole bases are explicit and never silently converted. Element
or other equivalent-mass factors are supplied as exact numerator/denominator
ratios <=1, with sources; division rounds bounds outward. They are never
computed from guessed structures. All contributions and rule/input provenance
survive in the report.

- An interval wholly below the threshold or a reviewed excluding condition
  produces `not_applicable` for that rule only.
- A definitely sufficient concentration with reviewed scope/conditions produces
  `applicable` when every required input is resolved.
- Threshold-straddling intervals, conflicting evidence or unmodelled legal
  conditions produce `needs_review`.
- Missing identities, group memberships, relationships, factors, concentration,
  compatible basis, exclusions, composition or source editions produce
  `insufficient_information`. They never become a definitive negative by default.

Custom rule sets can target exact CAS identities or reviewed groups. Salt,
hydrate and isomer relationships require explicit sourced facts and an expressly
included form. Neither equal parent names nor structural similarity establishes
legal scope. Closed concentration intervals, incomplete mixtures, duplicate
component IDs, invalid percentages, broken evidence and conflicting Boolean
facts are all checked. Incomplete composition cannot establish a negative by
ignoring unlisted material.

```python
from chemilva import regulatory
report = regulatory.evaluate_mixture(mixture_dict, as_of="2026-12-27")
report = regulatory.evaluate_mixture(mixture_dict, as_of="2026-12-27", rules=reviewed_rules_dict)
```

```sh
chemilva mixture reviewed-mixture.json --as-of 2026-12-27
chemilva mixture reviewed-mixture.json --rules reviewed-rules.json --as-of 2026-12-27
```

The JavaScript package (`chemilva-wasm`) exposes `mixture_evaluate_json(mixture_json, as_of,
rules_json?)`. `chemilva-sds::Document::mixture_input()` exports composition for
subsequent review with unknown forms and empty group/relationship/factor/fact
collections. It does not invent these inputs and rejects precision beyond the
mixture representation. Portable fixtures are explicitly synthetic QA only;
no synthetic production legal catalog is provided.

Rebuild and independently verify all 649 real-source rules offline:

```sh
python3 scripts/generators/import_prtr_mixture_rules.py \
  crates/chemilva-regulatory/data/mixture/prtr-order.json \
  --act crates/chemilva-regulatory/data/mixture/prtr-act.json \
  --retrieved-on 2026-12-27 --output local-rules.json
python3 scripts/checks/check_prtr_mixture_data.py
```

Source reuse follows [e-Gov PDL1 terms](https://laws.e-gov.go.jp/terms), separately
from the code license. Source hashes and edition/effective dates are retained.
Changing special designations, conversion lists, list sizes or threshold text
forces importer review instead of silently guessing new legal semantics.

## Name candidates and bundled laws

`suggest_names(text, limit)` returns the entries of the bundled Japanese lists
with a name containing `text`, as `{cas_numbers, names, laws}`, ignoring width,
case, kana and hyphens. Entries with the same CAS numbers are one candidate, and
a group entry keeps its numbers together. It proposes what the lists contain,
including entries not in effect on a given date; it does not decide which
substance was meant, and the exact lookups are unchanged. `bundled_laws()` lists
the laws that have a bundled list and the period each edition covers. In
JavaScript these are `regulatory_suggest_json` and `regulatory_laws_json`.

## Hierarchical formulations

`composition::Composition` expands a product made of substances and of other
items into per-substance ranges of the product. In JavaScript it is
`composition_expand_json(input)`; there is no Python or command line binding.

```rust
use chemilva_regulatory::composition::expand_json;
let out = expand_json(r#"{"product":"P","items":[
  {"id":"A","basis":"mass_percent","lines":[
    {"component":{"kind":"cas","cas":"71-43-2"},"percent":{"min":"70","max":"70"}},
    {"component":{"kind":"cas","cas":"108-88-3"},"percent":{"min":"30","max":"30"}}]},
  {"id":"P","basis":"mass_percent","lines":[
    {"component":{"kind":"item","id":"A"},"percent":{"min":"60","max":"60"}}]}]}"#)?;
assert!(out.contains(r#""cas":"71-43-2","total":{"min":"42","max":"42"}"#));
# Ok::<(), chemilva_regulatory::Error>(())
```

- A line's `component` is `cas`, `item` or `undisclosed` (with an optional
  `name`). A line without `percent` is 0 to 100 percent, never zero.
- `unknown` holds undisclosed lines and, unless the item is
  `composition_complete`, what its lines may leave unaccounted for. A disclosed
  substance may also be part of it, so its `total` is not an upper limit then.
- All results are on the product's basis. An item on another basis needs a
  `conversions` entry on the line (`basis`, `percent`, `references` into
  `sources`); without one the line is 0 to 100 percent (`basis_not_converted`).
- Each step down the tree rounds the lower bound down and the upper bound up, in
  units of 10⁻⁹ percent.
- A cycle, a reversed range, amounts that cannot make up an item, more than 64
  nested items or more than 100,000 paths are errors.

## Handled amounts (PRTR)

`handled::handled_json` (JavaScript: `prtr_handled_json`; no Python or command
line binding) splits the quantities issued in a Japanese fiscal year into the
substances of the bundled 化管法 list.

```rust
use chemilva_regulatory::handled::handled_json;
let out = handled_json(r#"{"fiscal_year":2026,
  "issues":[{"item":"P","quantity":{"value":"30","unit":"kg"}}],
  "items":[{"id":"P","basis":"mass_percent","composition_complete":true,"lines":[
    {"component":{"kind":"cas","cas":"108-88-3"},"percent":{"min":"70","max":"70"}},
    {"component":{"kind":"cas","cas":"7732-18-5"},"percent":{"min":"30","max":"30"}}]}]}"#)?;
assert!(out.contains(r#""handled_kg":{"min":"21","max":"21"}"#));
# Ok::<(), chemilva_regulatory::Error>(())
```

- `issues` take `kg`, `g`, `t`, `L`, `mL` or `m3`. A volume needs a `density`
  (`min`, `max`, `unit: "kg/L"`, `references` into `sources`).
- `items` are as for [hierarchical formulations](#hierarchical-formulations). An
  issued item must be on a mass basis. Without `composition_complete`, what the
  lines leave unaccounted for is unknown: `handled_kg.max` is `null`.
- The threshold (1 %, or 0.1 % for specified Class I, both inclusive) applies to
  the sum of all substances under one ordinance number. An item whose range
  straddles it is in `undecided_items` and counts towards `max` only.
- A designation counted as an element or without water needs a `conversions`
  entry (`cas`, `basis` such as `鉛` or `anhydrous`, `numerator`,
  `denominator`, `references`). No factor is estimated. Other conditions in a
  designation's note are not decided.
- Class II substances are `not_reportable`. CAS numbers that are not on the list
  are in `not_in_source_list`, which does not mean they are out of scope.
- `warnings` names an issued item that contains another issued item.
- The result is not the law's whole handled amount (which includes manufacture
  and other use), does not evaluate excluded products (solids, sealed, consumer,
  recycled) and does not decide whether a report is due. Release amounts are not
  estimated.
- A year that begins before the list took effect (2023-04-01) is not calculated.
  A year that ends after the list was last verified says
  `outside_snapshot_period`.

## International source editions

Explicit local source adapters and exact source-identifier indexing cover EU
REACH/CLP, US TSCA, CN IECSC, the CN Catalogue of Hazardous Chemicals and KR
K-REACH. See the [source/terms/import guide](../../docs/reference/international-regulatory-sources.md)
for supported official formats, real validation evidence, edition bounds and
incomplete-inventory semantics. No foreign database is redistributed; all
runtime lookups remain offline. Source absence never provides legal clearance.

## Structural definitions of PFAS (feature `structure`)

`pfas_screen` compares a SMILES with the definition of the OECD (2021) and with
the three structural units of the United States TSCA section 8(a)(7) rule
(40 CFR 705.3), and returns the matching atoms, the source and the day it was
read. The definitions differ: trifluoroacetic acid meets the first only. A match
does not say that a substance is regulated. A missing or unreadable structure,
or one with `*`, is `undetermined`. The definition of the EU restriction
proposal is not included.

Checked against a list compiled by others, the 3,715 structures of the OECD's
2018 PFAS list (NORMAN-SLE S25, CC BY 4.0): 3,706 meet the OECD 2021
definition, 2 do not (perfluorobutadiene and octafluoronaphthalene, which have no
saturated CF2 or CF3) and 7 are undetermined (structures with `*`, and one the
SMILES reader rejects). 3,689 meet a TSCA unit, 19 do not. The list has PFAS
only, so wrong matches are not measured. A list of fluorinated substances that
someone else judged not to be PFAS is still needed for precision and specificity;
no such list has been obtained (the EPA CompTox site was not reachable from the
build environment), so none is claimed.

```sh
chemilva pfas --smiles "OC(=O)C(F)(F)F"
```
