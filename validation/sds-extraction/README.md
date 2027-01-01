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

# NIST: download the SDSs listed in ../nist-sds/cases.json and convert each with
# `pdftotext -layout <srm>.pdf <srm>.txt`
python3 validation/sds-extraction/evaluate.py nist target/debug/chemilva <dir> test

# MHLW: pages are fetched into a cache directory and are not redistributed here
python3 validation/sds-extraction/mhlw.py target/debug/chemilva <cache> test
```

Results: [`../results/sds-extraction.json`](../results/sds-extraction.json)
holds counts, source URLs, page hashes and the expected values. No SDS text is
bundled.
