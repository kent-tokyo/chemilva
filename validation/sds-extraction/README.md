# SDS composition extraction

How well `chemilva sds --extract` reads section 3. The idea of scoring value
accuracy and row completeness separately comes from
[ExtractBench](https://arxiv.org/abs/2607.29677); none of its code or data is used.

Counts are given as correct/total. The samples are small: a full score on 165
rows does not show an error rate below 1 in 165.

## Held-out documents

The reader's rules were fixed in commit `8a6f704` before these were run.

| | NIST SDSs (English) | MHLW model SDSs (Japanese) |
|---|---|---|
| Documents | 46 | 29 |
| Rows found | 165/165 | 29/29 |
| CAS number equal | 165/165 | 29/29 |
| Concentration bounds equal | 161/161 | 16/16 |
| Rows reported that are expected | 165/168 | 29/29 |
| Documents called `complete` | 0/46 | 13/29 |
| `complete` although something differs | 0 | 0 |

- The three extra NIST rows are table rows without a CAS number (soil matrix,
  rhenium and vanadium nitrate). The frozen expected values list only rows with
  one.
- No NIST document is `complete`: these SDSs hold prose and notes in section 3,
  which are reported as `unread`.
- The first MHLW run reported one false `complete` (7722-84-1). The checker
  did not read the full-width `＞`; the reader's answer was right. The checker
  was fixed and both runs are kept in the results file. One page (108-95-2)
  returned 404 and was not measured.
- Names are not scored on the real documents: there is no independent list of them.
- Only lines from `pdftotext -layout` (NIST) and HTML table rows (MHLW) were
  measured. Scanned pages and other layouts were not.

## SDS PDFs published by companies

52 PDFs from company sites and distributors (28 Japanese, 24 English; 38
suppliers; 47 mixtures; 297 rows), fetched on 2027-01-01. Rules were not
changed. The expected values were transcribed from page images by Claude before
either reader was run, and were not checked by a second person. The documents
are not a random sample, so these are not rates for SDSs at large.

| | Engine, ja | Engine, en | Studio, ja | Studio, en |
|---|---|---|---|---|
| Rows found | 154/162 | 103/131 | 113/162 | 122/131 |
| Lower bound equal | 126/154 | 76/103 | 81/113 | 66/122 |
| Upper bound equal | 107/154 | 54/103 | 75/113 | 50/122 |
| Rows reported that are expected | 157/182 | 103/209 | 113/195 | 113/727 |
| Documents with no row found | 3/28 | 0/24 | 4/28 | 1/24 |
| Wrong amount shown as certain | 19/116 | 6/59 | 21/85 | 34/81 |
| `complete` although something differs | 0/28 | 0/24 | n/a | n/a |

"Engine" is `pdftotext -layout` followed by `chemilva sds --extract` (needs
`poppler-data` for Japanese fonts). "Studio" is chemilva-studio 1.11.0's own
PDF reader; it proposes a component for a CAS number anywhere in the file, which
is why few of its rows are expected. "Certain" means `stated` in the engine and
not `unsure` in Studio.

No document was called `complete`, but the engine did state wrong amounts:
16 of the 25 are in one document that wraps `10% ~ 15%` over two lines. Other
causes seen in the page images:

- A number from another column is taken as the amount (a Japanese register
  number such as `1-23`, or a specific concentration limit).
- A decimal comma (`1 - 2,9`) is cut at the comma.
- Where the name, CAS number and amount sit on different lines of one table
  cell (common in EU layouts), the amount is attached to a row without a number
  and the CAS number is left `not_stated` or `invalid`.

Two documents had no usable text layer. One kit with a composition section per
part was not transcribed. Reproduce with `company.py fetch`, then
`company.py score` (build the Studio reader as described in
`company-studio.mjs`).

### After the concentration fixes

The figures above are the first, independent measurement. The engine rules were
then changed against these same documents, so the following is development data:

| Engine | before | after |
|---|---|---|
| Stated amounts that are wrong | 25/175 | 0/172 |
| Upper bound equal, ja | 107/154 | 124/154 |
| Upper bound equal, en | 54/103 | 58/103 |

**Correction to the Studio figures.** `company-studio.mjs` first ran only Studio's
line-by-line reading, which the app uses where the engine finds no composition
section. It now follows the screen: Studio's lines go to the engine, and its own
reading is the fallback. Read that way, certain amounts that differ were 36/160
with the old engine and are 25/159 with this one. Of the 25, 18 are one-sided
limits that Studio writes as a range to 0 or 100 % by design, and 7 are rows
without a CAS number in one document that the scorer paired out of order (every
certain amount there is one the document states).

**Documents not used for the rules.** On 17 other published SDSs (URLs in the
results file), every stated amount was compared with the page image: 0 of 113
wrong with the fixes, 1 of 114 before (a version number). Claude made the
comparison and no one else has checked it. It covers wrong stated amounts only,
not rows left out, and the documents are mostly clean ruled tables.

### Ingredients whose CAS number is on a later line

Many EU SDSs put the name and amount on one line and the identifiers below.
The reader now joins them, within one entry. The same 52 documents are
development data for this change:

| Engine, en (52-document set) | before | after |
|---|---|---|
| Rows found | 103/131 | 131/131 |
| Upper bound equal | 58/103 | 128/131 |
| Rows reported that are expected | 103/196 | 131/132 |
| Stated amounts that are wrong | 0/58 | 0/128 |

Japanese on the same set changed little (upper bound 124/154 to 125/154).

**Documents not used for the rules.** 27 further English SDSs (137 rows,
[`company-holdout.json`](company-holdout.json)), collected after the rules were
fixed in commit `dd58e9f`. Claude transcribed the expected values from page
images before running either reader; no one else has checked them. They come
from the same kinds of sites as the first set, several from the same makers, so
they are not a random sample.

| Engine, en (27 new documents) | before | after |
|---|---|---|
| Rows found | 132/137 | 132/137 |
| Lower bound equal | 92/132 | 112/132 |
| Upper bound equal | 86/132 | 113/132 |
| Rows reported that are expected | 138/196 | 134/149 |
| Stated amounts that are wrong | 3/82 | 3/116 |
| `complete` although something differs | 0/27 | 0/27 |

**Later, tuned on these 27, so they are development data now.** Ranges written
as `2.5 <= x % < 10` and ranges wrapped after `- <` are now read. Stated amounts
that are wrong: 0/117 (was 3/116); upper bound equal 115/132. Still left
without an amount: tables that give bare numbers under a `%[weight]` column.
Ingredients listed in running prose are not found.

### Four languages

29 more SDSs ([`company-languages.json`](company-languages.json)): 9 English,
8 Japanese, 9 Chinese, 3 Korean. Claude transcribed the expected values from
page images; no one else has checked them. Most come from a few makers
(Henkel, AkzoNobel, Fujifilm Wako), and the Korean set is very small, so these
are not rates for SDSs in a language.

Measured with the rules fixed at `f851f16`:

| | en | ja | zh | ko |
|---|---|---|---|---|
| Rows found | 49/49 | 35/37 | 35/36 | 5/5 |
| Upper bound equal | 49/49 | 26/35 | 13/35 | 4/5 |
| Rows reported that are expected | 54/59 | 35/36 | 35/59 | 5/6 |
| Stated amounts that are wrong | 0/54 | 0/26 | 0/12 | 0/4 |

Most Chinese misses were a `CAS 号码:` line that was not joined to its
ingredient and a range split as `1- <   2.5 %`. Both are fixed, on these
documents, so the following is development data: Chinese upper bound 35/35,
rows reported that are expected 35/39, no wrong stated amount in any language.

Japanese misses are mostly reagent tables with bare numbers under
`重量パーセント` beside a molecular weight column; both numbers are left as
ambiguous.

### Ingredients without a CAS number

Over the three company sets above (after the fixes):

| Set | found | bounds equal | wrong stated amounts |
|---|---|---|---|
| 52 documents (development) | 57/57 | 56/57 | 0 |
| 27 documents | 1/5 | 1/5 | 0 |
| 29 documents, four languages | 8/11 | 8/11 | 0 |

The misses on the 27 documents are ingredients listed in running prose.

### OCR on page images

One composition page from each of 20 of the documents, rendered at 200 dpi.
PP-OCRv5 server models for ocrs-cjk, `jpn+eng` or `eng` for Tesseract 5.

| | Tesseract | ocrs-cjk `2f72f76` | ocrs-cjk `9bfd7a4` | ocrs-cjk `c0cf4e4` |
|---|---|---|---|---|
| CAS numbers read | 114/121 | 14/121 | 33/121 | 120/121 |
| Amounts on the CAS line | 75/120 | 4/120 | 11/120 | 87/120 |
| Seconds for 20 pages, 4 cores | 38 | 1330 | 851 | 854 |

`9bfd7a4` is the head of [ocrs-cjk#1](https://github.com/kent-tokyo/ocrs-cjk/pull/1) (closed);
`c0cf4e4` is the merge of [ocrs-cjk#3](https://github.com/kent-tokyo/ocrs-cjk/pull/3),
which recognizes table cells separately. On these pages it reads more CAS
numbers and amounts than Tesseract, but takes about 23 times as long. Only
these two figures were scored: names, wrong extra text and table layout were
not. Reproduce with `company_ocr.py`.

#### mojifolia

The same pages and scoring with [mojifolia](https://github.com/kent-tokyo/mojifolia)
`ede1a93`, by model set:

| | PP-OCRv5 mobile | PP-OCRv6 small | PP-OCRv5 server |
|---|---|---|---|
| CAS numbers read | 121/121 | 121/121 | 121/121 |
| Amounts on the CAS line | 86/120 | 86/120 | 84/120 |
| Seconds for 20 pages, 4 cores | 64 | 50 | 1008 |

The server set is not shipped with mojifolia; it was built from the models used
for ocrs-cjk. `--tables --format csv` with v6 small kept 107/121 CAS numbers;
with the fix in [mojifolia#1](https://github.com/kent-tokyo/mojifolia/pull/1),
119/121. Row structure in the CSV was not scored
([mojifolia#2](https://github.com/kent-tokyo/mojifolia/issues/2)). Reproduce with
`company_mojifolia.py` on the images that `company_ocr.py` wrote.

### The text of `chemilva mhlw extract-text`

The tables above take the text of `pdftotext -layout`. Chemilva 0.15.0 reads PDFs
itself, and its text lost the columns of tables. Both paths on the same documents,
rows with both bounds right (2027-01-02, development data):

| Documents | Rows | `pdftotext -layout` | 0.15.0 | with the cells kept apart |
|---|---|---|---|---|
| 52, English | 131 | 128 | 45 | 127 |
| 52, Japanese | 162 | 120 | 40 | 113 |
| 27, English | 137 | 115 | 47 | 116 |
| 29, four languages | 127 | 99 | 48 | 109 |

The Japanese shortfall on the 52 documents comes from a defect of the PDF library,
which garbles documents whose `/ToUnicode` map holds a legacy-encoded name
([harumi#270](https://github.com/kent-tokyo/harumi/issues/270)). The rows of the
Chinese documents on the `pdftotext` path depend on `poppler-data`, which was not
installed for this run.

## Synthetic documents

180 documents in Japanese, English, Chinese and Korean, in nine layouts
(table, spaced columns, wrapped name, one item per line, trade secret, balance,
two CAS numbers on a line, wrong check digit, trailing prose). They were used to
develop the reader, so they are a regression test, not a measurement: CI fails
when a withheld value gets a number or a wrong result is called `complete`.

## Development documents

47 NIST SDSs and 10 MHLW pages were used while writing the rules.

## Reproduce

```sh
cargo build -p chemilva-cli
python3 validation/sds-extraction/evaluate.py synthetic target/debug/chemilva

# Company SDSs
python3 validation/sds-extraction/company.py --list company-holdout.json fetch <dir>
python3 validation/sds-extraction/company.py --list company-holdout.json score target/debug/chemilva <dir>

# NIST: download the SDSs listed in ../nist-sds/cases.json and convert each with
# `pdftotext -layout <srm>.pdf <srm>.txt`
python3 validation/sds-extraction/evaluate.py nist target/debug/chemilva <dir> test

# MHLW: pages are fetched into a cache directory and are not redistributed here
python3 validation/sds-extraction/mhlw.py target/debug/chemilva <cache> test
```

Results: [`../results/sds-extraction.json`](../results/sds-extraction.json)
holds counts, source URLs, page hashes and the expected values. No SDS text is
bundled.

## Composition table from page images

`company_pages.py` renders the same 20 pages as `company_ocr.py` at 200 dpi, reads
them with mojifolia (`local-v6.toml`, PP-OCRv6 small), passes the words, boxes and
confidences to `chemilva sds --extract`, and scores the rows of the resulting table.
The text layer of the same page is scored beside it. Expected rows are those whose
CAS number is on the page; rows without one are left out. 4 pages do not hold the
section heading and were given one. 2027-01-01; one PDF (en34) had changed since
the expected values were written. mojifolia took 64 s for the 20 pages.

| | OCR, ja | Text layer, ja | OCR, en | Text layer, en |
|---|---|---|---|---|
| Rows found | 68/68 | 68/68 | 53/53 | 53/53 |
| Rows with the right bounds | 43/67 | 45/67 | 29/53 | 29/53 |
| Found rows that are expected | 72/81 | 72/81 | 53/72 | 53/79 |
| Wrong amount among drafted rows | 0/23 | 0/23 | 0/17 | 0/17 |

The limit is now the reading of table layouts, not the recognition: OCR matches the
text layer except for two rows, where a dash in an empty cell was read as `1` or `一`
([mojifolia#3](https://github.com/kent-tokyo/mojifolia/issues/3)). These documents are
development data, so this is not an accuracy figure for new documents.

## Scanned PDFs from end to end

`company_scans.py` turns the same 20 pages into PDFs that hold only an image (200 dpi)
and scores the text of `chemilva mhlw extract-text`, with the built-in
mojifolia 0.2.0 and with Tesseract 5 (`jpn+eng`). 2027-01-02, 4 cores.

| | mojifolia, ja | Tesseract, ja | mojifolia, en | Tesseract, en |
|---|---|---|---|---|
| CAS numbers read | 68/68 | 66/68 | 53/53 | 44/53 |
| Amounts on the CAS line | 54/67 | 44/67 | 32/53 | 31/53 |
| Seconds for 10 pages | 39 | 44 | 46 | 28 |

The figures differ from the comparison of the engines above because Chemilva renders
at 300 dpi and uses Tesseract's plain text. English pages take longer with mojifolia
because `auto` also tries the Korean model on lines without kana.

Chemilva has since stopped using Poppler and Tesseract. With harumi rendering the
pages at 300 dpi the counts for mojifolia are the same (68/68 and 54/67, 53/53 and
32/53); 10 pages took 25 s in Japanese and 36 s in English. `company_scans.py` now
measures that only; the Tesseract figures were made with 01e1178.
