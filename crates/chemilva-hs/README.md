# chemilva-hs

Offline tariff tables for chemicals: HS chapters 28, 29 and 38, with Japan's
nine-digit statistical codes for imports and exports. It looks up codes and
searches descriptions in Japanese and English, and suggests candidates for a
single substance. It does **not** classify goods or
replace a ruling from customs.

```rust
use chemilva_hs::{Direction, State, Table};

let table = Table::japan(Direction::Import)?;
let day = "2026-12-28".parse()?;

let result = table.lookup(&"2914.11".parse()?, &day);
assert_eq!(result.state, State::Found);
assert_eq!(result.entry.unwrap().node.name, "アセトン");

let found = table.search("methanol", &day, 5)?;
assert_eq!(found.matches[0].entry.node.code.as_str(), "290511");

// A chapter outside the tables is reported, not forced into one of them.
assert_eq!(table.lookup(&"3004".parse()?, &day).state, State::OutOfScope);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Through the facade crate: enable `chemilva`'s `hs` feature and use
`chemilva::hs`. On the command line: `chemilva hs search methanol --as-of 2026-12-28`.

## Suggesting a code

`Estimator::suggest` takes what is known about one product and returns
candidates with their evidence. It is a starting point for review, never a
ruling, and it reports no probability.

```rust
use chemilva_hs::{Composition, Direction, Estimator, Product, Status, Table};

let estimator = Estimator::new(Table::japan(Direction::Import)?)?;
let mut product = Product {
    name: None,
    cas: Some("1310-73-2".into()),
    smiles: None,
    composition: None,
    intended_use: None,
    preparation_function: None,
    direction: Direction::Import,
    as_of: "2026-12-28".parse()?,
};
assert_eq!(estimator.suggest(&product)?.status, Status::NeedsInformation);

product.composition = Some(Composition::AqueousSolution);
assert_eq!(estimator.suggest(&product)?.candidates[0].code.as_str(), "281512");
# Ok::<(), Box<dyn std::error::Error>>(())
```

Candidates come from a list of about 90 substances that tariff lines name (CAS
numbers added by chematic), from exact matches of a name with a tariff line,
and, with the `structure` feature, from a SMILES.
An inorganic compound is read by its formula, that is its cations and anions, and
usually reaches six digits of chapter 28; compounds of precious metals, rare
earths and mercury go to 28.43, 28.46 and 28.52, organic or not. Double salts
other than alums, complexes and mixed anions get no answer, and goods of chapters
25 and 31 such as sodium chloride and ammonium nitrate are named as such.
For organic compounds, functional groups give a heading of chapter 29, and a subheading where the
table's split settles it: a compound a line names, or the "other" line once the
named ones are excluded. Otherwise it gives the four-digit heading with its
subheadings listed. Salts and hydrates are read as their one organic part
(chapter 29 note 5(C)). A group or element the rules do not recognise, sugars,
glycosides and steroids give no heading. Uses that belong to
chapters 30 to 33 are `out_of_scope`. A preparation, or a solution whose solvent
suits it to a use, is not a chapter 28 or 29 product: its chapter 38 heading
follows from `preparation_function`, and without one the answer is
`needs_information`. Candidates list their Japanese nine-digit lines.

With the `sds` feature (`chemilva`'s `hs-sds`), `Product::from_sds` reads a
`chemilva-sds` document. It sets the composition only for a complete list with one
substance of at least 99 %, or one substance in water.

### Published rulings

`Suggestion::precedents` lists up to five of Japan Customs' advance rulings
(事前教示回答事例, chapters 28, 29 and 38) whose description mentions the
product's name, those naming it first. A ruling binds customs only towards its
applicant, for a limited time and under the tariff of that time. It is something
to read: it never adds, removes or ranks a candidate.

`preparation_function` also reaches chapter 38 headings such as
`culture_medium` or `biodiesel`, and six digits for `insecticide`, `herbicide`,
`fungicide`, `disinfectant` and the catalyst kinds. `residual` (38.24) means you
have ruled out every other heading. `foundry_binder` and `mortar_or_concrete` are
3824.10 and 3824.50. `surface_active_or_cleaning`, `lubricant`, `wax`, `polish` and
`polymer` are `out_of_scope` with the heading or chapter to look at.

| Status | Meaning |
|---|---|
| `single_candidate` / `multiple_candidates` | Candidates that meet the conditions checked. |
| `needs_information` | For example the composition is unknown. No candidate is given. |
| `conflicting_evidence` | CAS, name and structure point to different lines. |
| `out_of_scope` | A chapter note or the product form sends it elsewhere. |
| `unknown` | Nothing here reads it. |

## Agreement and questions

A suggestion also carries `agreement`, one entry for each level (chapter,
heading, subheading, national line) of the first candidate, and `questions`, the
missing information as questions in English and Japanese.

The kinds of evidence are the substance list (CAS number and name count once,
because both come from it), the tariff description and the structure. A level is
`agreed` when at least two of them give the code, none gives another and no
candidate competes; `review` with one source or a difference; `insufficient`
when nothing speaks. No source names national lines: one line under the
subheading takes its verdict. Agreement changes neither the candidates nor the
status, rulings of other applicants do not vote, and `agreed` is not a ruling.

## Measured accuracy

`tests/evaluation.rs` runs the 19 chapter 29 and 38 cases that Japan Customs
published as classification examples (輸入貨物の品目分類事例), as listed on
2026-12-28. The inputs were typed by hand from each case's description, and the
SMILES for three of them were written from the stated name.

The first version's rules were written before the cases were read. It answered
9 of 19 with the right chapter and heading, and **got 0 of 19 to six digits**,
because it named headings only for those goods.

Six-digit resolution was then added from the tariff table's own wording: a
heading with a single subheading, a name inside a line that lists several, and
an optical-isomer mark before a name. This was done after reading the cases, so
the figures below are not a blind measure.

| Measure | Result |
|---|---|
| Cases answered with a candidate | 9 of 19 |
| Chapter and heading correct, of those answered | 9 of 9 |
| Six digits correct | 4 of 19 (5 more stop at the heading and list its subheadings) |
| Held back, no candidate | 10 |

This is a small sample and does not show how the tool performs on other goods.

### Set-aside rulings

Half of the 392 published advance rulings for these chapters (by a hash of the
registration number) was not read while the rules were written. Inputs are typed
by hand from each description with the ruled code hidden, by the same author as
the rules. `tests/rulings_evaluation.rs` runs them and fails if a result drops.

| Measure | 68 rulings, first run | 30 more, first run | 30 more, now | 68, now |
|---|---|---|---|---|
| Cases answered with a candidate | 26 of 68 | 9 of 30 | 9 of 30 | 27 of 68 |
| Chapter correct, of those answered | 26 of 26 | 9 of 9 | 9 of 9 | 27 of 27 |
| Heading correct, of those answered | 22 of 26 | 7 of 9 | 8 of 9 | 25 of 27 |
| Six digits correct, where six were given | 12 of 15 | 3 of 4 | 3 of 3 | 16 of 18 |
| Wrong single candidate | 5 | 2 | 1 | 0 |

The two first-run columns are the independent measures; the "now" columns are
checked against the code by the tests. The wrong answers of the
68 were then read and the rules corrected, so the last column is a regression
result, not accuracy on unseen goods. The second sample was typed after those
corrections; one of its two wrong answers was a bug in reading nitrate esters,
since fixed (now heading 8 of 9, one wrong single candidate: a foaming agent
that customs put in 38.24). Check a candidate before relying on it.

#### 109 further rulings (first run, 2027-01-01)

The 87 set-aside rulings not typed before, and 22 rulings of chapters 34 and 39
(which the tables do not hold) picked by a hash of their numbers. Inputs were
typed with the codes hidden after the rules were fixed, by Claude, without a
second person checking them. The rules were not changed for these cases. Each
case and its source URL is in `tests/data/ruling-cases-3.json`.

| Measure, 87 cases of chapters 28, 29 and 38 | First candidate | Any of three |
|---|---|---|
| Cases answered with a candidate | 25 of 87 | 25 of 87 |
| Chapter correct | 25 of 25 | 25 of 25 |
| Heading correct | 23 of 25 | 24 of 25 |
| Six digits correct, where six were given first | 9 of 11 | 9 of 11 |

None of the 22 goods of other chapters was given a candidate. One single
candidate was wrong (38.16 for a product customs put in 38.24), and no level
reported as `agreed` was wrong. Most cases of chapter 38 get no candidate: they
are preparations whose heading depends on a function the input cannot state.

The 62 cases of chapters 28, 29 and 38 without a candidate, by what customs ruled:

| Ruled | Cases | What was missing |
|---|---|---|
| 38.24, other lines | 35 | Residual heading: given only once every other heading is ruled out |
| 29.01 (paraffin blends), 29.23, 29.36, 29.38, 29.40 sugar syrups and one impregnated cloth | 18 | Typed as a preparation from the name alone, so chapter 29 was not tried |
| 29.40 sugars and one 29.34, with a structure | 4 | No rule reads sugars or that ring |
| 38.24 named lines, 38.08, 38.14 | 4 | The function was not among those the input could state |
| 38.24 with no function asked | 1 | Composition typed as stabilized |

#### Chapter 28 alone

The remaining 21 rulings of chapter 28 were typed after the rules for inorganic
compounds were written and before their codes were looked at. The person typing
knew that all of them were ruled into chapter 28, and wrote the SMILES from the
name in the ruling.

| Measure | Before the rules | First run | Now |
|---|---|---|---|
| Cases answered with a candidate | 5 of 21 | 15 of 21 | 14 of 21 |
| Six digits correct, of those answered | 5 of 5 | 14 of 15 | 14 of 14 |
| Wrong single candidate | 0 | 1 | 0 |

The wrong one was potassium trifluorozincate, a double salt of 2842.90 that the
rules had put in 2826.90. Three of the unanswered cases are nonwoven cloth
soaked in a salt, and two are mixed oxides without a stated formula.

A stated use as a fertiliser does not settle the chapter: candidates are kept and
`chapter_31_listed_goods` is asked for.

## What a lookup means

| State | Meaning |
|---|---|
| `found` | The code or description is in the table. |
| `not_found` | The chapter is held, but nothing matched. |
| `out_of_scope` | The chapter is not held. This says nothing about the goods. |
| `outside_source_period` | The basis date is before the table's version or on or after 2028-01-01, when HS 2028 enters into force. |

`basis.newer_than_verification` is true when the basis date is later than the day
the table was last compared with Japan Customs, which revises its tariff during
the year. A description often reads only together with its `groups` and its
parent codes, so both are returned.

## Data

| Table | Source version | Effective from |
|---|---|---|
| `jp-import` | 実行関税率表 (Japanese and English) | 2026-12-03 |
| `jp-export` | 輸出統計品目表 (Japanese) | 2026-01-01 |
| `jp-rulings` | 事前教示回答事例 (392 rulings, short extracts) | retrieved 2026-12-29 |

Retrieved from Japan Customs on 2026-12-28 and reused under the Public Data
License 1.0 (<https://www.customs.go.jp/kyotsu/rules.htm>). The descriptions were
extracted and reformatted; duty rates, units and other columns are omitted.
出典：税関ホームページ（<https://www.customs.go.jp/>）を加工して作成。 Each file
records the URL and SHA-256 of every page it came from. Rebuild them with
`scripts/build_data.py` and
`scripts/build_rulings.py`.

The WCO's nomenclature text and Explanatory Notes are not included.
