# Changelog

`chemilva-resolver` has [its own changelog](crates/chemilva-resolver/CHANGELOG.md).

## [Unreleased]

### Added

- `chemilva-hs`: vitamins, lecithin and rutin are found by CAS number or name
  (29.36, 2923.20, 2938.10).
- `chemilva mhlw ocr-models fetch` and `status` download the OCR models ahead of the
  first scan and check each file against its checksum. `fetch` also replaces a file
  whose content differs.
- `chemilva mhlw extract-text --words` and `chemilva_mhlw::extract_words` give the
  words of a PDF or an image with their places and, for scans, the OCR confidence,
  as JSON that `chemilva sds --extract` reads. An amount that OCR was not sure of
  then stays out of the draft. On 20 scanned pages of the validation set, 4 of 48
  Japanese amounts that would have been drafted were held back (none of the 48 was
  wrong), and no English ones.

- `chemilva-hs`: `PreparationFunction` takes foundry binders (3824.10) and mortar or
  concrete (3824.50), and names the heading or chapter to look at for cleaning
  preparations, lubricants, waxes, polishes and polymers, which the tables do not
  hold.

### Changed

- `chemilva-hs`: `PreparationFunction` is `non_exhaustive`, so a Rust `match` on it
  needs a wildcard arm.
- `chemilva-sds`: a comparator that ends its cell, as in `1≧`, `10>` and `5≦`, is
  read as a limit of the amount, the way Japanese composition tables write it. These
  amounts were left as ambiguous before.

## [0.15.1] - 2027-01-02

### Fixed

- `chemilva-mhlw`: the text of a PDF keeps table cells apart again, with a tab
  between them. In 0.15.0 the columns of a table ran together, so that
  concentrations were often not read, or read wrongly, from PDFs that 0.14.0 read
  well. Text drawn twice for a bold look is read once. A page with rotated or
  vertical text is read as before.
- `chemilva-mhlw`: harumi 1.39.2, so that Japanese PDFs whose font maps hold a
  legacy-encoded name no longer come out as unrelated characters.

## [0.15.0] - 2027-01-02

### Breaking

- `chemilva-mhlw`: HTTPS no longer uses `ring`, which contains C and assembly, but
  [graviola](https://crates.io/crates/graviola). It runs on 64-bit x86 (most
  processors since about 2014) and 64-bit ARM with the cryptography extensions; the
  feature `mhlw` no longer builds for other processors. A program that
  uses the crate has to create the client for `lookup_cas` and `enrich_composition`
  with the new `http_client_builder()`, because a plain `reqwest::Client::new()`
  panics unless the program has a cryptography provider of its own.
- `chemilva-mhlw` no longer calls `pdftotext`, `pdftoppm` (Poppler) or `tesseract`.
  Nothing has to be installed for scans. `CHEMILVA_MOJIFOLIA_MODELS=off` now turns
  OCR off.
- `chemilva mhlw eval-corpus` no longer needs Python: its quality checks are built
  in, with the same 145 rules. `--qc-script` and the use of
  `tools/quality_check.py` are gone. A report in `validation_reports/` is now one
  JSON line, without the `QC-` text lines before it. Full-width digits in CAS numbers and dates
  compare as equal to half-width ones.
- `chemilva-resolver`: the feature `inchi` is off by default; see its changelog.

### Changed

- `chemilva-mhlw`: scanned PDFs and images are read with mojifolia without any
  setup. The engine is built in, so the `mojifolia` command is no longer needed.
  The first scan downloads the models (about 44 MB) into the user's cache
  directory. `CHEMILVA_MOJIFOLIA_MODELS` may still name another manifest.
- Text of PDFs is read with harumi only. The cells of a table row stay on one line.

## [0.14.0] - 2027-01-02

### Added

- `chemilva-transport`: `us49::hazmat_source()` returns where the bundled table
  came from without reading its rows.
- `chemilva-mhlw`: scanned PDFs and images are read with
  [mojifolia](https://github.com/kent-tokyo/mojifolia) when
  `CHEMILVA_MOJIFOLIA_MODELS` names its model manifest. Table cells of one row stay
  on one line. Tesseract reads the pages mojifolia cannot, and everything when the
  variable is not set, as before.

### Changed

- Faster, with unchanged results: mixture classification (2.6 to 6 times) and its
  explanation, HS search and suggestion (20 times or more), name candidates, SDS
  composition extraction, MHLW reading, and the first load of the Japanese lists
  and of the sea transport table.
- Faster again, with byte-identical results: warm and cold lookups in the
  Japanese lists, name candidates, HS lookup, search, suggestion and table load,
  the first transport lookup, GHS statements, SDS composition extraction and
  statement checks.
- The first lookup by name in the Japanese lists now builds the name index, which
  used to be built when the list was loaded. Lookups by CAS number do not.

## [0.13.0] - 2027-01-01

### Breaking

- `chemilva-classify`: `Resolution` has the new public fields `status`, `partial`,
  `sets` and `limit_reached`, so Rust code that builds the struct itself no longer
  compiles. Code that only reads results is not affected.

### Added

- `chemilva-classify`: `resolution` now has a `status`, `partial` (an ingredient that
  settles a held result in part of its range, with what is missing for the rest),
  `sets` (two or three ingredients together, marked proven or sampled only) and
  `limit_reached`.
- `chemilva-sds` composition extraction takes words with positions (`pages` in
  JSON, `extract_pages` in Rust and Python), so any OCR engine can feed it. Rows and
  cells are rebuilt, each line keeps its place on the page, and a component read
  with confidence below 0.8 stays out of the draft (`low_confidence`). `needs_ocr`
  says whether a page's text layer is too poor to read.
- Python `classify(..., explain=True)`, JavaScript `classify_mixture_explained_json`
  and the `explain` argument of the MCP tool `classify_ghs_mixture`.
- Pull requests are compared with their base: fixed workloads may not become more
  than 1.3 times slower, and the Rust libraries' public API may not break without
  a new version number.
- PFAS definitions are checked against the structures of the OECD's 2018 PFAS
  list, and HS suggestions against 109 further advance rulings (first run:
  answered 25 of 87, headings 23 of 25 right, none of 22 goods of other chapters
  answered). No rule changed.
- Lean: the ingredients a range search leaves free can be moved onto the limits
  of the sum and of the unknown share.

### Fixed

- `classify --explain` no longer counts compositions that cannot add up to 100 % as
  open, and no longer drops everything it found when the search reaches its limit. On the
  121 NIST results held by ranges, one ingredient now settles 34 (14 in 0.12.0).
- `chemilva-sds` composition extraction gives a CAS number on a later line to the
  ingredient named above it, the layout of many EU SDSs. It also reads an amount
  written beside "Trade Secret", keeps proprietary ingredients, drops zero padding
  from CAS numbers and no longer reads dated page footers as rows. On 27 English
  SDSs not used for the rules, upper bounds read correctly went from 86/132 to
  113/132.
  Ranges written as `2.5 <= x % < 10`, wrapped after `- <` or split as `1- <   2.5 %`
  are read, as are Chinese `CAS 号码:` lines.

## [0.12.0] - 2027-01-01

### Added

- `chemilva-classify`: `classify_explained` / `classify_explained_json` and CLI
  `classify --explain`. For a result held because the concentration ranges reach
  different results, `Outcome.resolution` names the ingredients whose own
  concentration settles it and cuts their range where the result changes (to one
  unit, 10^-9 percent). It is computed by classifying again with one range narrowed;
  no rule is repeated. `classify` and `classify_json` are unchanged. On the 121 NIST
  results held by ranges, one ingredient settles 14 (11.6 %); the rest need several
  ranges narrowed together. Python and WASM do not expose it yet.

### Fixed

- `chemilva-sds` composition extraction no longer states a wrong concentration in
  the cases found on 52 published SDSs (25 of 175 stated amounts before, 0 of 172
  after). A bare number counts only when it is all its cell says (not a hazard
  category or registration number); CLP limits such as `C ≥ 3 %` and Japanese
  gazette numbers beside an amount are skipped; decimal commas are read; a range
  split over two lines is joined, and one that stays incomplete, or `1≧`, is left
  to a person. The rules were written against those documents, so this is not an
  independent accuracy figure.
- `docs/accuracy.md`: the range comparison is 20,000 compositions and 260,000
  classification comparisons, not 260,000 compositions.

## [0.11.0] - 2027-01-01

### Added

- `chemilva-regulatory` (feature `structure`): `pfas_screen` compares a SMILES
  with the OECD 2021 and US TSCA 8(a)(7) structural definitions of PFAS. CLI
  `pfas`, Python `regulatory.pfas_screen`, WASM `pfas_screen_json`; facade
  feature `pfas`.

### Fixed

- `chemilva-classify`: the eye class no longer counts a skin class of any kind as
  knowledge about the eye. An ingredient that states skin category 2 (or "not
  classified") and no eye class now leaves the eye class unknown, so the result is
  held instead of "not classified". Only a skin corrosive is known to damage the eye.
  Found by reading the NIST comparison one difference at a time (four results).
- `chemilva-classify`: a skin or eye category 2 ingredient below 1 % is no longer
  added to the weighted sum 10 x corrosives + irritants (Annex I 3.2.3.3.1,
  3.3.3.3.1; JIS Z 7252 tables 9 and 11). 10 x 0.99 % + 0.5 % no longer reaches 10 %.
  Found by the new JIS reference cases.

### Added

- `chemilva-hs`: `Suggestion.agreement` (how far independent evidence agrees at
  each level) and `Suggestion.questions`. In Rust, code that builds a
  `Suggestion` by hand has to set the two new fields.
- `chemilva-sds`: `extract` reads the composition section of a supplier's SDS
  text (Japanese, English, Chinese, Korean) without a model or network, and
  lists every line it could not assign. CLI `sds --extract`, Python
  `sds.extract`, WASM `sds_extract_json`. Figures in
  [validation/sds-extraction](validation/sds-extraction/README.md).
- Validation: the JIS Z 7252 reference set grows from 50 to 360 cases. The 310 new ones
  are built by `validation/jis-mixtures/reference.py` from the tables of the Ministry of
  Health, Labour and Welfare document, without calling the engine.
- Validation: the NIST comparison gives the cause of each held result, the share of
  results decided together with the share that equals the SDS, and the origin of each
  difference; `--nite` adds the NITE integrated GHS classes from a local copy as a second
  source (totals only are stored). The one-by-one reading is in
  `validation/nist-sds/less-severe.md`.
- Benchmarks: the acute toxicity search with 16, 20 and 24 ingredients. Above 14 ranged
  ingredients the search is not started and the result is held.

## [0.10.0] - 2027-01-01

### Added

- `chemilva-regulatory`: `handled::handled_json`, the annual handled amount per
  substance under Japan's PRTR/SDS law from issued quantities and formulations
  (WASM: `prtr_handled_json`). (#49)
- `chemilva-regulatory`: law `cn_hazchem`, China's Catalogue of Hazardous
  Chemicals. The list is not bundled; importers read the ministry's 2015 table
  (2,828 numbers with hazard categories) and the 2022 and 2026 notices from files
  you download. (#59)

- Validation: `chemilva-classify` compared with 93 real safety data sheets of
  NIST reference materials, ingredient classes taken from CLP Annex VI
  ([`validation/nist-sds`](validation/nist-sds/README.md), figures in
  [docs/accuracy.md](docs/accuracy.md)). Selection and lookup rules were fixed
  before the run; every difference has a reason computed from the input. No SDS
  and no regulation text is bundled, only the extracted values with the source
  URL and a hash.

### Fixed

- Import tools: the CLP Annex VI reader no longer stops with "unsupported layout"
  on PyMuPDF 1.26 and later, which reads the amendment-mark margin of some pages
  as a twelfth column. The 4,418 entries are unchanged.

- `chemilva-classify`: `specific_limits` on a component, the specific
  concentration limits published for that ingredient (CLP Annex VI). They replace
  the generic limits of the categories they name (Annex I 1.1.2.3), add a
  classification where they name another category, and take the ingredient out of
  the summation of skin, eye and aspiration; a limit given for an aquatic or
  acute class, which Annex VI states as an M-factor or an ATE instead, gives
  `undetermined`. Found by the comparison with real safety data sheets, where it
  decides the sub-category of 17 acid solutions and the repeated-exposure class of
  the lead and mercury ones.

### Changed

- Rust API: `chemilva_classify::Component` has a new public field
  `specific_limits`, and `chemilva_regulatory::registry::Law` has a new variant
  `CnHazchem`. Code that builds the struct field by field or matches the enum
  exhaustively needs an update. JSON input without the field is read as before.
- `chemilva-hs`: a SMILES of an inorganic compound now gives its chapter 28 line,
  usually to six digits; before, it gave none. On 21 customs rulings of chapter 28
  not used while writing the rules, answers rose from 5 to 15, 14 of them right to
  six digits. The wrong one, a double fluoride, now gets no candidate. A chapter 28
  line found by CAS number or name is checked against the formula.

## [0.9.2] - 2026-12-31

### Changed

- `chemilva-classify`: the acute toxicity search over concentration ranges updates
  its sums by the component that changed instead of adding them up again. It is
  about four times faster with 14 ranged components (complete mixture: 3.2 ms to
  0.71 ms; incomplete: 5.6 ms to 1.5 ms). The results and `points_evaluated` are
  unchanged.

### Fixed

- `chemilva-mhlw`: URL input also refuses `localhost.` and `*.localhost`.
- `chemilva-mhlw`: a source-verification finding is printed once as
  `[SourceVerify]`, not as `[WARN][SourceVerify]`.
- `chemilva-hs`: acid halides and halogenated or nitrated acids took the
  subheading of the parent acid. They now take the "other" line (chapter 29
  subheading note 1): ethyl chloroformate and 2-chloropropionic acid are
  2915.90, not 2915.13 and 2915.50. A substituent on an ester's alcohol no longer
  moves an acrylate, methacrylate or benzoate off its line, and halogenated
  ketones and quinones take 2914.79.
- `chemilva-hs`: esters of oxalic, adipic, azelaic, sebacic, oleic, linoleic and
  linolenic acid take the line that names them, and branched C16 and C18 acids
  no longer take the palmitic and stearic acid line.

## [0.9.1] - 2026-12-31

### Added

- MCP `lookup_un_number`: `as_of` picks the edition of Japan's air or sea list.
  It is refused for `us49`, which has no editions to choose from.

### Fixed

- `chemilva-classify`: a single composition with exactly 10 % of unknown acute
  toxicity was held as `straddles`; formula 1 applies up to and including 10 %.

### Added (validation)

- Comparison with go-clp on 10,000 mixtures, concentration ranges, missing
  information and invalid input, with every result counted once
  (`validation/results/classification-accuracy.json`, `docs/accuracy.md`).
- 50 hand-derived JIS Z 7252 cases (`validation/jis-mixtures`) and a sheet for a
  comparison with NITE-Gmiccs (not run).
- Lean: a range search needs at most one free ingredient per slope class
  (`formal/classify/lean/Classify/Search.lean`).

### Changed

- `chemilva-classify`: the acute toxicity search over concentration ranges is two
  to four times faster from eight ranged components (14 ranged components of a
  complete mixture: 10.5 ms to 3.0 ms). The results and `points_evaluated` are
  unchanged.

## [0.9.0] - 2026-12-31

### Changed

- `chemilva-classify` acute toxicity with concentration ranges: the least and
  the most severe result come from one search instead of two (about twice as fast
  for an incomplete mixture), and only compositions that can exist are
  evaluated: the sum of the concentrations is at most 100 %, and exactly 100 % for
  a complete mixture. A complete mixture whose ranges straddled only because of
  compositions adding up to more or less than 100 % is now decided. A search over
  a complete mixture is slower than before, as its region is the 100 % plane.
- `at_lower` and `at_upper` of a `straddles` verdict are documented as the mildest
  and the most severe result found in the ranges (their meaning since 0.7.1), and
  the limitation text no longer says the ends are calculated.

### Added

- `chemilva-mcp` on PyPI: a small package that starts the MCP server
  (`uvx chemilva-mcp`), listed on the MCP Registry.
- `Outcome.search` (`ranged_components`, `points_evaluated`, `limit_reached`,
  `total_limited`) for outcomes whose ranges were searched; absent for single
  concentrations. A new field of `Outcome`: struct literals need it.
- `docs/acute-ranges.md` and a benchmark (`cargo bench -p chemilva-classify`).

## [0.8.0] - 2026-12-30

### Added

- `chemilva-mcp`, a Model Context Protocol server over stdio in the Python
  package, with five read-only tools: Japanese regulation check, GHS mixture
  calculation, SDS check, HS code search and UN number lookup.
- `Label.issues` (severity, code, subject, language) and `Label.status`
  (`complete`, `needs_review`, `incomplete`).
- `check_label` compares a printed or edited label with its declarations: CLI
  `statement --check-label`, Python `ghs.check_label`, JavaScript
  `ghs_check_label_json`.
- `LabelRequest::no_hazards_confirmed` (a new field: struct literals need it).
- `chemilva_ghs::chinese_characters`.

### Changed

- `requires_review` is now true in more cases: hazard codes that match no
  declared category or come without one, contradicting categories, an empty
  request, a hazard code in the precautionary list or the reverse, and
  categories that CLP does not adopt under `rules: clp`. Codes in the wrong
  list are no longer printed.
- Lower-case `h`, `p` and `euh` prefixes and repeated languages are normalised.
- `script_language` and `detect_language` answer `zh` where Chinese characters
  do not clearly show simplified or traditional.
- Package home pages point to https://chemilva.com.

### Fixed

- HS suggestion: phosphate esters (e.g. triethyl phosphate) were read as
  phosphites of heading 29.20; they now take 29.19.
- Reading MHLW SDS data: a component named only under `CommonName.OtherName`
  now keeps its name instead of being read as unnamed.

## [0.7.1] - 2026-12-30

### Fixed

- `chemilva-classify` decided the acute toxicity of a mixture with concentration
  ranges from the lower and upper ends only. When more than 10 % is unknown
  the numerator of the formula changes, so a point inside the ranges could
  give another category, in either direction (for example oral, incomplete
  mixture: ATE 140 at 10-20 % and ATE 100000 at 20-40 % gave category 4, but
  20 % and 20 % is category 3). It now searches every corner of the ranges and
  the points where the unknown share is exactly 10 %, and answers `undetermined`
  (`straddles`) when they differ. Point concentrations give the same results as
  before. More than 14 ranged components give `undetermined` (`missing_input`).

## [0.7.0] - 2026-12-30

### Added

- Japanese SDS section titles (`sds_heading(n, "ja")`, from JIS Z 7253:2019 as
  listed by MHLW); Japanese sheets are now recognised by their titles.
- `chemilva_ghs::detect_language` answers from section titles, then from the
  writing system, and names the evidence and other languages in the sheet.
  `check_sds_headings` lists which of the 16 titles a text prints.
- `chemilva_ghs::label` assembles signal word, pictograms and statements of
  declared categories in several languages; what cannot be decided is listed as
  unresolved. CLI `statement --label`, Python `ghs.label`, JavaScript
  `ghs_label_json`.
- `statement_source`, `heading_source` and `statement_languages` name the
  document and version each language comes from.

### Fixed

- `chemilva-classify` answered `not_classified` for respiratory and skin
  sensitisation, germ cell mutagenicity, carcinogenicity and reproductive
  toxicity although an unknown ingredient below 1 % could already reach the
  class limit (0.1 %, reproductive toxicity 0.3 %). These are now
  `undetermined` (`unknown_components`), under both rule books.
- `chemilva-mhlw` reported a German, French or other EU data sheet as English
  and passed that on to the model. It now names the language of the titles,
  gives no language hint and infers the EU.
- SDS label checks: a type B self-reactive substance or organic peroxide needs
  GHS01 and GHS02; GHS04 may be left out beside GHS02 or GHS06; H229 on
  aerosols, H221 for flammable gas 1B and the desensitised explosive, lactation
  and ozone categories are known.

### Changed

- `statement --detect-language` also answers from the writing system (`evidence`
  says which) and adds `headings_matched` and `also`. `statement` output carries
  `source` and `heading_source`.

## [0.6.0] - 2026-12-30

### Added

- `chemilva-transport` `jp_ship`: the amendment to 別表第一 of 2026-11-30, in force
  from 2027-01-01 (54 UN numbers changed, among them new entries UN3561 to
  UN3564 and the deletion of UN2941).
- `jp_ship` and `jp_air` requests take an optional `as_of` date. It chooses the
  edition; a date no bundled edition covers is an error. Responses carry `as_of`
  and `edition`.
- `StatementCheck` has `unfilled` and `requires_review`; `--fill-statements`
  names the codes left to complete on standard error.

### Changed

- Without `as_of`, `jp_ship` now answers from the 2027 list.
- `chemilva-classify` gives no category (`undetermined`, `unsupported_input`)
  where components mix mass and volume percent, or where the kind of percentage
  does not fit the stated physical state. It used to calculate and add a note.
- `has_blank` also finds optional parts in `[ ]` and `【 】` and parenthesised
  instructions such as `（…を記載する）`, so more published texts count as having
  a blank and `--fill-statements` keeps the stated text for them.
- `chemilva-classify` JIS rule book: skin corrosion now returns the sub-categories
  1A, 1B or 1C like the CLP book (the note on cumulative sums is part of
  JIS Z 7252). An ingredient published as "not classified" without an ATE now
  counts in the acute toxicity sum with the category 5 conversion value
  (JIS includes the category 5 range in "not classified"); one published as
  outside the scope of classification is still ignored. Checked against
  NITE-Gmiccs classification logic Ver.3.1 (2025-01); the numbers of
  figure 3.5.10 are unchanged from Ver.2.0.
- Task guides in `docs/guides/`, fuller crate READMEs, and clearer package
  descriptions, keywords, links and PyPI classifiers. No behaviour changes.

## [0.5.1] - 2026-12-30

### Fixed

- `chemilva-classify` left an ingredient below 1 % out of the acute toxicity
  estimate even when its ATE was known, so 0.2 % of a category 1 ingredient did
  not count. Known ATEs now count at any concentration (CLP 3.1.3.6.1 (a)); the
  1 % limit applies only to ingredients of unknown acute toxicity. Found by the
  new opt-in cross-check against go-clp (`scripts/checks/crosscheck_go_clp`).

## [0.5.0] - 2026-12-30

### Added

- `chemilva-classify` (CLP rule book) evaluates the lactation category, ozone
  layer, endocrine disruption for human health and the environment, and PBT,
  vPvB, PMT and vPvM, with limits checked against the consolidated CLP text of
  2025-09-01. These classes appear only when an ingredient states a
  classification for them and are otherwise listed in `not_evaluated`.
- Korean (`ko`) and Traditional Chinese (`zh-tw`) statement wording, signal words
  and SDS section titles, from the Korean Ministry of Employment and Labor notice
  and Taiwan OSHA's UN GHS annexes. `detect_sds_language` also tells both.
- Official wording of hazard and precautionary statements in the 24 EU
  languages (CLP Regulation, consolidated 2025-09-01) and in Japanese (MHLW
  translation of UN GHS Rev.7), with signal words and the SDS section and
  subsection titles of REACH Annex II: `chemilva_ghs::statement`, `signal_word`
  and `sds_heading`, `chemilva statement`, `chemilva.ghs.statement` (Python) and
  `ghs_statement` (JavaScript). Nothing is translated or composed; a text the
  sources do not give is absent.
- `chemilva sds --check-statements LANG` compares the H and P texts of MHLW
  exchange-format JSON with the published wording, and `--fill-statements LANG`
  prints the document with that wording (kept as stated where the published text
  has a blank). Rust, Python and JavaScript have the same functions.
- `detect_sds_language` (and `chemilva statement --detect-language`) tells the
  EU language of an SDS text from its Annex II section titles.

### Changed

- `chemilva-classify` (CLP rule book): the skin corrosion verdict can now be `1A`,
  `1B` or `1C`; it was always `1`. Code that compares the category with `1` needs
  to accept these. An ingredient without a sub-category still gives `1`, and the
  JIS rule book is unchanged.
- `chemilva-classify`: the texts in `not_evaluated` changed, with one entry per
  class under the CLP rule book.

## [0.4.0] - 2026-12-29

### Added

- `suggest_names` and `bundled_laws` in `chemilva-regulatory`
  (`regulatory_suggest_json` and `regulatory_laws_json` in JavaScript) list the
  substances of the bundled Japanese lists whose names contain a text, and the
  laws with a bundled list and their coverage periods
  ([#42](https://github.com/kent-tokyo/chemilva/issues/42)).
- `chemilva_regulatory::composition` and `composition_expand_json` (JavaScript)
  expand a product made of materials into per-substance ranges, with every
  contributing path and the undisclosed or unlisted share kept as unknown
  ([#40](https://github.com/kent-tokyo/chemilva/issues/40)).
- `chemilva-transport` `jp_ship`: UN number and name lookup in 別表第一 of Japan's
  notice on carriage of dangerous goods by sea (as amended 2025-01-01; the
  2027-01-01 amendment is not reflected). `chemilva transport --rules jp-ship`,
  `chemilva.transport.jp_ship` and `jp_ship_transport_json`.
- `chemilva-transport` `jp_air`: UN number and name lookup in 別表第一 of Japan's
  notice on carriage by air (version applying from 2027-01-01), with packing
  instructions and limits for passenger and cargo aircraft.
  `chemilva transport --rules jp-air`, `chemilva.transport.jp_air` and
  `jp_air_transport_json`.
- `chemilva-transport` `us49`: segregation for vessel (49 CFR 176.83) and
  aircraft (175.78) carriage, chosen with `"mode"`. The `limitation` text of
  `us49` results changed.

### Changed

- `chemilva-classify` now refuses a mixture declared `complete` whose maximum
  concentrations add up to less than 100 percent. Such input used to be
  classified as if nothing were unknown.
- `chemilva-sds` consistency checks add concentrations as exact fixed-point
  values, without a float tolerance. A value built in code with more than nine
  decimals is not summed and gives a `composition_basis` warning.
- `chemilva-hs`: a fertiliser use no longer returns `out_of_scope`; candidates
  are kept and `chapter_31_listed_goods` is asked for. An antifreeze or culture
  medium stated by function also offers 38.24, so it is no longer a single
  candidate.

### Fixed

- `chemilva-hs` reads common vitamins as 29.36, takes the ring or aromatic split
  of an acid from the acid and not from an ester's alcohol, and no longer reads a
  nitrate ester written `O=[N+]([O-])O` as a hydroxylamine.

## [0.3.0] - 2026-12-29

### Breaking changes

- `chemilva_hs::PreparationFunction` has new variants, which breaks exhaustive
  matches, and `chemilva_hs::Suggestion` has a new field, `precedents`.

### Added

- `chemilva-hs` shows Japan Customs' published advance rulings that mention a
  product (`Suggestion::precedents`), and reaches more of chapter 38 by
  `preparation_function`. Katakana and hiragana spellings of a name now match.
- `chemilva-hs` reads six-digit subheadings from a SMILES where the table's split
  settles them, and reads salts, more functional groups (acetals, sulphonamides,
  nitriles and other nitrogen, sulphur, phosphorus and silicon functions) and
  the compounds lines name.
- SDS section 14 against the US Hazardous Materials Table: `chemilva sds --us49`,
  `chemilva.sds.check_us49`, `sds_check_us49_json` and, in Rust,
  `chemilva_sds::check_us49` (feature `transport`; facade `sds-transport`). A
  difference asks for review; the consistency report is unchanged.
- `chemilva-transport` `us49`: UN number and name lookup in the Hazardous
  Materials Table of 49 CFR 172.101 (amended to 2026-12-23), packing groups,
  precedence of hazards and highway segregation. `chemilva transport --rules us49`,
  `chemilva.transport.us49` and `us49_transport_json`.
- `chemilva-transport` (facade feature `transport`): road carriage of Fire Service
  Act dangerous goods in Japan. Multiple of the designated quantity, hazard grade,
  container cautions, coverings, mixed loading and candidate class 4 categories.
  `chemilva transport`, `chemilva.transport.check_jp_road` (Python) and
  `check_jp_road_transport_json` (JavaScript) return the same JSON.
- `chemilva-classify` (facade feature `classify`): rule-based GHS classification of a
  mixture from published ingredient categories and concentrations, with the
  provision, limits and contributing ingredients in every result. The rule set is
  Regulation (EC) No 1272/2008, Annex I (consolidated 2025-09-01). Data that are
  missing give `undetermined`, never "not classified". Physical hazards are
  listed as needing tests.
- SDS checks of section 2 label elements against the declared category: missing
  or mismatched hazard statements, signal word and pictograms.
- SDS checks of boiling point, pH, kinematic viscosity, LD50 and acute aquatic
  values against the declared category.
- Reading MHLW exchange-format data takes product-level LD50 and acute aquatic
  values of sections 11 and 12, so that they are checked too.
- `chemilva mhlw --country jp` checks for each item that 労働安全衛生法第57条の2
  and 安衛則第34条の2の4 require to be notified.
- Sections that were not extracted are labelled in the output language in HTML.
- `sds --screen` reports `review_due` when a document listing an ISHL notified
  substance was issued more than five years before the basis date.
- `RuleBook::Jis` / `--rule-book jis` / `rule_book="jis"`: JIS Z 7252:2019 rule set for `chemilva-classify` (numbers checked against NITE-Gmiccs logic Ver.2.0): acute toxicity category 5 conversion values and aquatic Acute 2 and 3 summation.
- `chemilva classify`, `chemilva.classify.classify` (Python) and `classify_mixture_json` (JavaScript) return the same JSON; one golden file checks all four.

### Changed

- `chemilva-hs` no longer gives a single wrong heading for halogenated phenols
  and aldehydes, acetals, aspirin, sugars and steroids.
- `Percent` moved to `chemilva-core`. `chemilva_regulatory::mixture::Percent` is the same type.
- `sds --detailed` and `validate_detailed` in Python and JavaScript also run the
  checks across sections that `sds` already ran.

### Fixed

- `detect_language_from_file` and `detect_language_from_url` (and `chemilva mhlw
  detect-lang`) report an error when the input cannot be read, instead of
  answering with the default language.

## [0.2.0] - 2026-12-29

### Breaking changes

- `registry::Law` has three new variants, which breaks exhaustive matches.
- `chemilva-mhlw`, and the `mhlw` features that enable it, need Rust 1.95. The
  other crates still need 1.88.

### Added

- `@kent-tokyo/chemilva` on npm (`chemilva-wasm`): a JavaScript package with the
  regulation, mixture, GHS, SDS and HS functions. It has every function that `chematic-wasm` offered through
  its `regulatory`, `ghs` and `sds` features, with the same names.
- Three ISHL obligation lists from MHLW: concentration standard values
  (`jp_ishl_exposure_limit`), carcinogens with 30-year work records
  (`jp_ishl_carcinogen`) and skin-hazardous chemicals (`jp_ishl_skin`), with
  dates of application. `sds --screen` reports them, with `values` on each hit.
- `chemilva mhlw` checks SDS against EU (REACH Annex II) and US (OSHA) points:
  `--country eu` and `--country us`.
- Display labels in Japanese, English, Simplified and Traditional Chinese and
  Korean for laws, statuses, reasons and GHS endpoints (`Lang`, `label`,
  `endpoint_label`, `regulatory.label`, `ghs.endpoint_label`), with
  `chemilva regulatory --lang` and `sds --screen --lang`. Traditional Chinese
  endpoint names are also recognised.
- `chemilva mhlw` detects, reads and renders Korean (`--lang ko`). PDF output
  in Korean needs a font with Hangul, such as Noto Sans CJK.
- `chemilva-hs`: HS chapters 28, 29 and 38 with Japan's import and export
  statistical codes, lookup and Japanese/English search, `chemilva hs`,
  `chemilva.hs` and the facade's `hs` feature. It does not classify goods.
- SDS review status by area (`passed`, `needs_review`, `failed`,
  `not_evaluated`) and `chemilva sds --strict`.
- Comparison of two SDS revisions, with unit conversion for properties
  (`chemilva sds old.json --compare new.json`, `sds.compare`, `sds.load`).
- SDS schema version 2 with structured `details` for sections 1, 2, 3, 14 and
  15 and checks across sections. Version 1 documents are read unchanged.
- Identity cross-check, screening of all components against the Japanese lists
  (`--screen`, `sds.screen`) and the effect of a revised list on stored
  documents (`--impact`, `sds.assess_changes`).
- Read and write the MHLW SDS data exchange format v1.0 (`--from-mhlw`,
  `--to-mhlw`, `sds.from_mhlw`, `sds.to_mhlw`).
- `chemilva-ghs`: endpoint keys and category comparison across Japanese,
  English, Chinese and Korean notation.
- `chemilva mhlw` reads CSV, TSV, Markdown, ODS, XLSB, DOCM, RTF, ODT, PPTX and
  scanned images (PNG, JPEG, TIFF; needs `tesseract`), and text files in
  Shift_JIS and other non-UTF-8 encodings.
- `chemilva mhlw render --to` also writes Markdown, plain text and XLSX.
- `to-json --input-dir` now converts every readable format, including TXT,
  Markdown and HTML files, which sends them to the chosen LLM provider.

### Changed

- `chemilva sds`, the Rust JSON helper and the Python report now include
  `status` and `checks`.
- A component whose CAS number is withheld now produces the review warning
  `withheld_identity`.
- GHS conflicts are judged by meaning instead of exact text, in SDS validation
  and in `ghs` lookup results. Qualifier-only differences and wording that
  cannot be compared have their own codes (`ghs_qualifier_difference`,
  `ghs_comparison_undetermined`).
- Chemilva is developed in this repository. Versions up to 0.1.0 were released
  from [kent-tokyo/chematic](https://github.com/kent-tokyo/chematic), commit
  `d59098a0`. The move itself changed no API, command or Python module.
- The name resolver that was at the root of this repository is now the
  `crates/chemilva-resolver` workspace member.
- Internal refactoring of the regulatory, GHS, SDS and command-line code, with
  no change in behaviour or public API of its own.
- `chemilva-mhlw` draws PDF fields as tables (harumi 1.37.0, including fonts
  with CFF outlines), and labels HTML and PDF fields in the output language.
- Equal measured values in different units now count as conflicting evidence,
  and only percentages are added up to the concentration total.
- `chemilva-mhlw` reads spreadsheets with elixcee instead of calamine. A time in an `.ods` file is written `hh:mm:ss`, and a chart sheet in
  an `.xls` file no longer repeats another sheet's values.

### Fixed

- DOCX input reads table rows, tabs, line breaks and tracked insertions.
- URL input refuses error and redirect responses; URL and PDF vision results are
  normalized like file input.
- `render --to docx` keeps the requested `--lang`.
- A template with an unclosed `{{` no longer loses the rest of the document.

## [0.1.0] - 2026-12-28

- First release: the SDS, GHS, regulation and mixture code of chematic as
  independent `chemilva-*` crates, a `chemilva` command and Python package, and
  per-area SDS diagnostics.
- Opt-in `chemilva-mhlw` crate and `chemilva mhlw` commands: MHLW-format SDS
  generation, conversion, validation and rendering ported from sdsforge.
