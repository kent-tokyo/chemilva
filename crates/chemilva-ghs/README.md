# chemilva-ghs

Offline lookup and conservative normalization of **published GHS facts**.
This crate does not predict toxicity, classify products automatically, infer
H/P codes from molecular structure, or guarantee regulatory compliance.

## Data and meaning

Local integration verification of the NITE integrated workbook covered **3,476 source records × 35
endpoints**. Individual benzene/formaldehyde source pages additionally supply
published H/P wording, pictogram codes, signal words, classification years and
guidance. These are separate evidence editions, not a merged consensus.
There are 121,730 endpoint evidence rows including those two pages.

Bulk source cells have no H/P or label columns: `label_elements_reported` is
`false` and those fields remain empty. Empty fields therefore do not imply
that no label is needed. Use the explicit acquisition/import tools below to
add individual pages for any other published NITE record, or load local data
under the caller's rights. The acquisition path was also exercised on real
ethanol and sulfuric-acid pages, with separately acquired local data.

| State | Meaning |
|---|---|
| `classified` | Recognized published category syntax; qualifiers remain in `raw`. |
| `not_classified` | Source says the category does not apply; not a general safety claim. |
| `out_of_scope` | The endpoint is outside classification scope. |
| `insufficient_data` | Source says classification cannot be made. |
| `not_provided` | Source supplies no classification for this cell. |
| `unrecognized` | Preserve unfamiliar or mixed wording without forcing a category. |

Full-width category digits are normalized; original wording is retained.
`categories` lists literal tokens only, not unrestricted classifications.
For example, target-organ restrictions must still be read from `raw`.
Three mixed/qualified bulk cells remain explicitly `unrecognized`; they are
not dropped or converted into "not hazardous". Unknown future syntax also
stays visible. Conflicting endpoint wording across source evidence is listed
in `conflicting_endpoints`; the library does not choose a winner.

One benzene STOT endpoint publishes both **危険** and **警告** for different
qualified categories. `signal_words` retains both, with the category/target
organ text. H/P codes, pictograms and signal words are copied only from
published source rows. No category-to-label inference occurs.

## Rust

```rust
use chemilva_ghs::{Catalog, Identifier, LookupState};
let catalog = Catalog::from_json(&std::fs::read_to_string("local-catalog.json")?)?;
let result = catalog.lookup(
    &Identifier::Cas("71-43-2".into()), "JP", &"2026-12-27".parse()?
)?;
assert_eq!(result.state, LookupState::Found);
// Inspect every evidence record and its source before using its label data.
```

`Catalog::from_json` accepts a local JSON array of `Dataset` objects. Source
hashes, URLs, terms, processing disclosure and source locators are mandatory.
Inputs are trusted caller-held data, not authenticated publisher signatures.
No HTTP feature or network stack is enabled. The optional facade capability
is `chemilva = "0.1"`.

## Python and CLI

```python
from chemilva import ghs
catalog = ghs.Catalog(open("local-catalog.json").read())
result = catalog.lookup(cas="71-43-2", jurisdiction="JP", as_of="2026-12-27")
for evidence in result.matches:
    source = result.sources[evidence["dataset_id"]]
    print(source["url"], evidence["record"]["classifications"])

results = catalog.lookup_many([{"cas": "71-43-2"}, {"cas": "bad"}], as_of="2026-12-27")
assert isinstance(results[1], ghs.LookupError)
```

```sh
chemilva ghs --catalog local-catalog.json --cas 71-43-2 --as-of 2026-12-27
chemilva ghs --catalog local-catalog.json --input master.jsonl --as-of 2026-12-27
chemilva ghs --catalog local-catalog.json --name エタノール --as-of 2026-12-27
```

The JSONL protocol preserves physical line numbers and per-record errors,
with a 1 MiB line limit. Python `Catalog(datasets_json)` reuses a local index.
CAS/name queries never send confidential identities to an external service.
Groups and source records without confirmed CAS remain searchable by their
published names. The library never substitutes one representative CAS.

## WASM / Node

The JavaScript package is [`chemilva-wasm`](https://github.com/kent-tokyo/chemilva/tree/master/crates/chemilva-wasm).
`new GhsCatalog(datasets_json)` builds a reusable local index; `.lookup(query_json,
jurisdiction, as_of)` returns the same JSON schema as Rust/Python/CLI.
The one-shot `ghs_lookup_json` requires the local datasets argument. Missing
data produce an error, and no network request. The regulatory exports
are `regulatory_lookup_json` and `regulatory_screen_json`.

## Source acquisition, terms and updates

Source: NITE integrated GHS classification results, retrieved **2026-12-27**:
https://www.chem-info.nite.go.jp/chem/ghs/ghs_nite_download.html .
The source describes the latest integrated results and JIS 2019 presentation,
with explicit reasons for non-classification. It permits reference/copying
for GHS labels/SDS; responsibility for documents remains with their author.
Publisher terms apply separately from this crate's MIT/Apache code license.
These data were **processed by chematic, not created or endorsed by NITE**.

**No NITE GHS workbook, HTML page or transformed database is redistributed**
by this repository/package. The individual GHS terms allow reference/copying
for labels/SDS, but do not establish general database redistribution rights;
NITE's [general policy](https://www.nite.go.jp/homepage/policy.html) also applies.
Callers must review their intended use and any required permission. Code
licensing does not grant rights in acquired data. `Catalog::default()` is empty.

Imported datasets carry original SHA-256, attribution and processing notes.
`available_from` and exclusive `available_until` bound the verified edition,
by default to the retrieval day only. Retrieval does not establish historical
classification dates or future legal applicability.

Acquisition is a separate, explicit action. It sends only chosen public
classification IDs, not compound names, structures or a chemical master:

```sh
python3 scripts/generators/acquire_ghs_nite.py --download \
  --output new-source-directory --record-id m-nite-64-17-5
python3 scripts/generators/import_ghs_nite.py \
  new-source-directory/ghs-nite-all.xlsx \
  --html new-source-directory/m-nite-64-17-5.html \
  --retrieved-on YYYY-MM-DD --output local-catalog.json
```

Review source terms and the acquisition manifest first. The fetcher uses
verified HTTPS, size/time limits, one-second request spacing and a fresh
directory; source IDs are validated. The importer works locally (`openpyxl`
is needed for XLSX). Both unknown classifications and multiple published
signal words survive. Never invent missing code text or chemical identities.

`scripts/checks/check_ghs_nite_data.py` independently checks every raw bulk
cell with ZIP/XML readers and every locally acquired HTML label row with a separate
row-scoped parser. Negative controls reject generated bulk labels, dropped
H codes and lost qualified signal words. Source retrieval and local-data
loading do not establish that a classification is mandatory in all regions.

## Verification

Portable Rust/Python/CLI/Node tests use clearly labelled original synthetic
QA data, excluded from the published crate. Real-source integration tests
are opt-in. Local validation on 2026-12-27 checked all 121,730 endpoint rows,
including two full published HTML records and negative controls for lost codes
and qualified signal words. Reproduce after acquisition with:

```sh
export SCHEMATIC_GHS_NITE_DIR=/path/to/local-validation-sources
python3 scripts/checks/check_ghs_nite_data.py
python3 -m unittest scripts.tests.test_ghs_nite_import
cargo test -p chemilva-ghs --test nite_integration -- --ignored
```

The directory contains `ghs-nite-all.xlsx`, `ghs-benzene.html`,
`ghs-formaldehyde.html`, and their imported `nite-integrated.json`. These
real-source files stay with the caller and are not CI fixtures.

## Official statement wording

```rust
use chemilva_ghs::{Signal, sds_heading, signal_word, statement};
assert_eq!(statement("H225", "fr")?, Some("Liquide et vapeurs très inflammables."));
assert_eq!(signal_word(Signal::Danger, "de")?, Some("Gefahr"));
assert_eq!(sds_heading("2.2", "en")?, Some("Label elements"));
```

The command line form is `chemilva statement --lang de H225 P280`.
Languages: the 24 official EU languages, `ja`, `ko` and `zh-tw`. Irish has
statements only. The Japanese headings are the 16 section titles of JIS Z
7253:2019 as listed by MHLW; there are no Japanese subsection titles.
The EU languages carry the wording of CLP Regulation (EC) 1272/2008
(consolidated 2025-09-01) and REACH Annex II (Regulation (EU) 2020/878). `ja`
carries the MHLW provisional translation of UN GHS Rev.7 annex 3, so it can
differ from the EU wording and from JIS Z 7253. EUH statements have no Japanese
text, and UN categories that CLP does not adopt have no EU text. EUH201/201A and
EUH209/209A are not included.

`ko` carries annexes 2 and 4 of the Korean Ministry of Employment and Labor
notice on classification, labelling and MSDS (footnote marks removed). `zh-tw`
carries Taiwan OSHA's Traditional Chinese UN GHS annexes 3 and 4, which follow a
newer revision than the Japanese text: codes it has withdrawn, such as P201, and
codes whose text cell the file leaves empty, such as P501, are absent.
Simplified Chinese is not included.

`chemilva sds --check-statements ja document.json` compares the statement texts
of an MHLW exchange-format document with this wording, and
`--fill-statements ja` writes it into the document before rendering.
`chemilva statement --detect-language sds.txt` names the language of a data
sheet from its section titles, or else from its writing system, and says which
(`evidence`). Latin, Greek or Cyrillic text without enough titles is not assumed
to be English. Chinese characters that do not clearly show which writing system
is used give `zh` rather than `zh-cn` or `zh-tw`. `--check-headings sds.txt --lang ja` lists which of the 16 titles
a text prints; a supplier may word them differently.

### Which version each language follows

| Language | Statement wording from | Titles from |
|---|---|---|
| EU languages | CLP, consolidated 2025-09-01 | REACH Annex II, (EU) 2020/878 |
| `ja` | UN GHS Rev.7, MHLW provisional translation | JIS Z 7253:2019 |
| `ko` | Ministry of Employment and Labor notice | the same |
| `zh-tw` | Taiwan OSHA UN GHS annexes, newer than the Japanese | the same |

`statement_source(lang)` and `heading_source(lang)` return the title and URL, and
`statement_languages(code)` the languages that have a code. JIS Z 7253:2025
(December 2025; the 2019 edition may be used until 24 December 2030) follows GHS
Rev.9 and changes a number of H and P codes. It is not bundled.

### Labels

```sh
echo '{"classifications":[{"endpoint":"flammable_liquid","category":"2"}],
  "precautionary_statements":["P210"],"languages":["ja","de"]}' |
  chemilva statement --label -
```

The result has the signal word, pictogram codes (with those that may or must not
be shown, CLP Article 26 or with `"rules": "un"` UN GHS 1.4.10.5.3) and the
statements in each language. Nothing is classified or translated, and no
precautionary statement is chosen for you. A category with two possible
statements (target organ category 3, gases under pressure) is reported as
`choice_needed` until `hazard_statements` names one. Pictogram images, sizes and
the UFI are not part of the result. EU hazard classes given as EUH statements
(endocrine disruption, PBT and so on) have no category here; add their codes
under `hazard_statements`. Set `no_hazards_confirmed` for a product that needs no
hazard elements; without it an empty request is `nothing_declared`.

`issues` lists what was found, each with a `severity`, a `code` and, where it
applies, a `subject` and `language`. `status` is `incomplete` with any error,
`needs_review` with a warning and `complete` otherwise, and `requires_review` is
true unless it is `complete`. `complete` means that these checks found nothing;
it is neither an approval nor proof of compliance.

| Severity | Codes |
|---|---|
| error | `nothing_declared`, `no_hazards_contradicted`, `classification_missing`, `statement_conflict`, `conflicting_categories`, `category_unknown`, `choice_needed`, `code_unknown`, `wrong_list`, `text_missing`, `text_unfilled` |
| warning | `category_not_in_clp`, `many_precautionary_statements`, `nothing_declared` (EUH statements only), `conflicting_categories` (inhalation without the exposure form) |
| info | `may_omit` |

### Checking a printed label

After a label has been edited, `check_label` (`statement --check-label FILE`,
Python `ghs.check_label`, JavaScript `ghs_check_label_json`) compares it with the
declarations:

```json
{"elements": {"classifications": [{"endpoint":"flammable_liquid","category":"2"}],
              "precautionary_statements": ["P210"], "languages": ["en"]},
 "printed": {"pictograms": ["GHS02"], "product_identifier": "Solvent A",
             "supplier": {"name":"...", "address":"...", "telephone":"..."},
             "texts": [{"language":"en", "signal_word":"Danger",
                        "hazard_statements": [{"code":"H225","text":"Highly flammable liquid and vapour."}],
                        "precautionary_statements": [{"code":"P210","text":"..."}]}]}}
```

It reports missing or forbidden pictograms, a missing or different signal word,
missing or undeclared statements, a missing language, product identifier or
supplier detail, and blanks left in the text. Wording that differs from the
published text is a warning (`text_differs`); where the published text has a
blank and the fixed wording is kept, it is `filled_by_author` (info), and what
was written into the blank is not judged. Package quantity, UFI, label sizes and
layout are not checked.

A combined code such as `P305+P351+P338` is returned only when the source prints
it. Blanks such as `…` and `<…>` stay as published.

© European Union, https://eur-lex.europa.eu; only the Official Journal is
authentic. 出典：厚生労働省ホームページ（GHS 改訂7版 附属書3 仮訳）を加工して作成.
출처: 고용노동부 고시, 국가법령정보센터(law.go.kr). 資料來源：勞動部職業安全衛生署
(ghs.osha.gov.tw).

## Comparing published wording

`endpoint_key` gives one key for an endpoint named in Japanese, English, Chinese
or Korean, and `compare` judges two category strings as equivalent, different,
differing only in qualifiers, or undetermined. Wording that is not fully
understood is never called equivalent unless it is identical.

## Roadmap

- Simplified Chinese (`zh-cn`) statement wording. Candidate sources are the
  Chinese edition of [UN GHS Rev.10](https://unece.org/sites/default/files/2023-09/GHS%20Rev10c_0.pdf)
  and the Chinese national standard GB 30000.1-2024
  ([openstd.samr.gov.cn](https://openstd.samr.gov.cn/bzgk/std/newGbInfo?hcno=C008AEDBFD9A16F3C5BEB671C20618DD)).
  The files have to be obtained by hand: unece.org asks for a human
  verification, and openstd may do the same. Terms of reuse have not been
  checked for either.
