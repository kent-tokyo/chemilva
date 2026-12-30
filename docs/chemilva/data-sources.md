# Bundled data

Moved from `chematic-regulatory`; the only later change is the end of the verified period and the snapshot ids (kent-tokyo/chematic#2593). Code version, data version (the dataset id) and SDS schema version are separate. Terms of the sources apply separately from the code licence; attribution and processing notes are in each file's `source` block and in [the crate README](https://github.com/kent-tokyo/chemilva/blob/master/crates/chemilva-regulatory/README.md). The three ISHL obligation lists below were added after the move, on 2026-12-28; `scripts/checks/check_regulatory_sources.py` checks them against their originals. External snapshots load through `Catalog::from_json`, `Registry::from_json` and `RuleSet::from_json`. All files are under `crates/chemilva-regulatory/data/`.

## Processed datasets (matched at run time)

| Dataset file | Jurisdiction | Law | Version id | Period | Publisher and terms | Retrieved | Original |
|---|---|---|---|---|---|---|---|
| `jp-kakanho.json` | JP | JP-PRTR-SDS | `nite-jp-kakanho-2026-12-27-4068d8e568a6` | 2023-04-01 to 2026-12-27 (inclusive) | [National Institute of Technology and Evaluation (NITE)](https://www.nite.go.jp/chem/prtr/msds/msmate.html) | 2026-12-27 | `nite-kakanho-2026-12-27.xlsx` |
| `mixture/jp-prtr-rules.json` | JP | rules | `jp-prtr-sds-997960241acc0a9ed6d7` | 2026-12-27 onwards (verified to the retrieval date) | [e-Gov / Digital Agency](https://laws.e-gov.go.jp/terms) | 2026-12-27 | `mixture/prtr-order.json` |
| `mixture/jp-prtr-rules.json` | JP | rules | `jp-prtr-sds-997960241acc0a9ed6d7` | 2026-12-27 onwards (verified to the retrieval date) | [e-Gov / Digital Agency](https://laws.e-gov.go.jp/terms) | 2026-12-27 | `mixture/prtr-act.json` |
| `registry/jp-cscl-previous.json` | JP | jp_cscl | `jp_cscl-2026-12-27-5006bf3e22b8-adaa89cac8d7` | 2026-06-17 to 2026-11-22 (end exclusive) | [e-Gov / Digital Agency](https://laws.e-gov.go.jp/terms) | 2026-12-27 | `registry/cscl-previous-law.json` |
| `registry/jp-cscl.json` | JP | jp_cscl | `jp_cscl-2026-12-27-dd67146c44d6-51f65a2cd18c` | 2026-11-22 onwards (verified to the retrieval date) | [e-Gov / Digital Agency](https://laws.e-gov.go.jp/terms) | 2026-12-27 | `registry/cscl-law.json` |
| `registry/jp-ishl.json` | JP | jp_ishl | `jp_ishl-2026-12-27-b486c1f13907-46c9a62b50ea` | 2026-04-01 to 2028-04-02 (end exclusive) | [Ministry of Health, Labour and Welfare (MHLW)](https://www.mhlw.go.jp/chosakuken/index.html) | 2026-12-27 | `registry/ishl-20260605.xlsx` |
| `registry/jp-ishl-exposure-limits.json` | JP | jp_ishl_exposure_limit | `jp_ishl_exposure_limit-2026-12-28-dd7244ee8ba7-194ec2d993b8` | 2026-10-01 to 2027-10-02 (end exclusive) | [Ministry of Health, Labour and Welfare (MHLW)](https://www.mhlw.go.jp/chosakuken/index.html) | 2026-12-28 | `registry/ishl-exposure-limits-20261210.xlsx` |
| `registry/jp-ishl-carcinogens.json` | JP | jp_ishl_carcinogen | `jp_ishl_carcinogen-2026-12-28-84a4080981de-72c1c056f683` | 2026-04-01 to 2028-04-02 (end exclusive) | [Ministry of Health, Labour and Welfare (MHLW)](https://www.mhlw.go.jp/chosakuken/index.html) | 2026-12-28 | `registry/ishl-carcinogens-20260605.xlsx` |
| `registry/jp-ishl-skin.json` | JP | jp_ishl_skin | `jp_ishl_skin-2026-12-28-02736deb435e-1bccf23a73c0` | 2026-04-01 to 2027-04-02 (end exclusive) | [Ministry of Health, Labour and Welfare (MHLW)](https://www.mhlw.go.jp/chosakuken/index.html) | 2026-12-28 | `registry/ishl-skin-20260401.xlsx` |
| `registry/jp-pdscl-act.json` | JP | jp_pdscl | `jp_pdscl-2026-12-27-debf2748cccb-5bcb8eb32053` | 2025-06-01 onwards (verified to the retrieval date) | [e-Gov / Digital Agency](https://laws.e-gov.go.jp/terms) | 2026-12-27 | `registry/pdscl-act.json` |
| `registry/jp-pdscl-order.json` | JP | jp_pdscl | `jp_pdscl-2026-12-27-9dd465f2d0c6-198a0efc0cf1` | 2025-11-01 onwards (verified to the retrieval date) | [e-Gov / Digital Agency](https://laws.e-gov.go.jp/terms) | 2026-12-27 | `registry/poisons-law.json` |

## File hashes (SHA-256)

Originals are the publisher's files as retrieved; processed files are derived from them. `tests/chemilva/baseline.json` and `intended.json` check every one.

| File | Kind | SHA-256 |
|---|---|---|
| `jp-kakanho.json` | processed | `8435fda8c3c889e81d41e8abe9c03fdd99dcca37aa162d6b4ef646c3ad18bd6c` |
| `mixture/jp-prtr-rules.json` | processed | `f856941ae228360d599b0b5ac2a6bbe484c7e1fa218cd62b9589cd6965bcbbc5` |
| `mixture/prtr-act.json` | original | `c9fc0c43d97f4765ef7994788c319c5a546234a8d0608ecfe020b0383fc4c867` |
| `mixture/prtr-order.json` | original | `6d2ae980880e5b1b2ca6a1ba3a0fd693b01f212303d2bab81ebfc74823a49190` |
| `nite-kakanho-2026-12-27.xlsx` | original | `4068d8e568a6da3c7a9af35ad5821851298af6be105cfea65d011fbfa422ec8b` |
| `registry/cscl-law.json` | original | `dd67146c44d6aff098014a9536d82ac8f0d23874edc55e4156b89203e6e0902f` |
| `registry/cscl-previous-law.json` | original | `5006bf3e22b8981c32569209923a81e51cb388d9e182ab9f4c6a3004f5c092e9` |
| `registry/ishl-20260605.xlsx` | original | `b486c1f13907865c83ee2b405dffbc318e7378bf57359a7c458521f4cbac94a6` |
| `registry/jp-cscl-previous.json` | processed | `addf7fb336db4968d8fa6b8d2f84fe86366f2278e5f90a4e449fe3560cd0d560` |
| `registry/jp-cscl.json` | processed | `6f38062256fc91409c3f4e04389b7b973367ba8761f6b8ce3b265d9f58b26fa5` |
| `registry/jp-ishl.json` | processed | `d0780eddb4949b018dfdac21f84702b9a2644f389d6e5de7138232f594bf869b` |
| `registry/jp-ishl-exposure-limits.json` | processed | `5b7c04fdc7a1815c83dc43fd10c6791c974ae2b75403ba8257afcf1b4dd73fb2` |
| `registry/ishl-exposure-limits-20261210.xlsx` | original | `dd7244ee8ba7f44c670720d260bcc25a96d5c4c4c84075fdbfabfc1e7fb3d041` |
| `registry/jp-ishl-carcinogens.json` | processed | `d2abd7ff96e07672842e85997c230c54350ffd254908b9805a4bcb806b3d3524` |
| `registry/ishl-carcinogens-20260605.xlsx` | original | `84a4080981debb06bab618de0be1749a516548c5b7c0e35b13ddb298ea72bcff` |
| `registry/jp-ishl-skin.json` | processed | `a2178b2f491db3f2000af9f6be36d62d8a9b19ccd54ca6ba8ddf27ea30f2ed68` |
| `registry/ishl-skin-20260401.xlsx` | original | `02736deb435eb96adfc7acad8e103c779441c4f70b394c3114d0b93307a0bb73` |
| `registry/jp-pdscl-act.json` | processed | `19599dca987f230030eae00138a4f06ece30deab06413420f3ca48e758798b39` |
| `registry/jp-pdscl-order.json` | processed | `def57fc58998a59ef8494217eed424ffaeabd2c18773a1277b54ac37cd8b7894` |
| `registry/pdscl-act.json` | original | `debf2748cccb476fbc0bfab80aba87b4490a064e83e87d6883d28dca5028d0fd` |
| `registry/poisons-law.json` | original | `9dd465f2d0c672997482f983ad1f137d49fb581e610c67a638eecdfe679de338` |

## chemilva-ghs

`crates/chemilva-ghs/data/statements.json`: statement wording, signal words and
SDS headings, built by `scripts/generators/import_ghs_statements.py` from the
files it lists (EU, Japan, Korea, Taiwan). Each source URL and SHA-256 is recorded in the file; the
originals are not committed. Retrieved 2026-12-29; the Japanese SDS titles (MHLW 001266476.pdf)
and annex 4 on 2026-12-30.

## chemilva-hs

`crates/chemilva-hs/data/jp-{import,export}.json` are extracted from Japan
Customs tariff pages under the Public Data License 1.0. Each file records the
URL, retrieval date and SHA-256 of every page; the pages themselves are not
committed. `crates/chemilva-hs/scripts/build_data.py` rebuilds them.

## chemilva-mhlw

`src/schema/generated.rs` was generated by sdsforge from the MHLW SDS data
exchange format item-definition workbook, and `src/ghs_codes.rs` holds GHS H/P
statements, as published in sdsforge-core 0.6.0. Neither the workbook nor any
corpus file is in this repository. MHLW content is reusable under PDL 1.0 with
attribution and a note that it was modified; the crate README carries both.

## chemilva-transport

`crates/chemilva-transport/data/us-hmt.json` and `us-tables.json` are extracted
from 49 CFR parts 172, 173, 175, 176 and 177 as published by eCFR, amended to 2026-12-23,
by `scripts/generators/import_us_hmt.py`. They are a US government work. Each
file records the URL and the SHA-256 of the source XML; the XML is not committed.

`jp-ship.json` is 別表第一 of 船舶による危険物の運送基準等を定める告示, extracted from
[the MLIT PDF](https://www.mlit.go.jp/maritime/content/001892633.pdf) (amended
2025-01-01) by `scripts/generators/import_jp_ship.py`. `jp-ship-2027.json` holds
the rows changed by the amendment in force from 2027-01-01, transcribed from the
官報 of 2026-11-30 (号外第259号, pages 31 and 32) by
`scripts/generators/apply_jp_ship_2027.py`. The gazette is free to read online
for 90 days; its pages are not committed.

`jp-air.json` is 別表第一 of 航空機による爆発物等の輸送基準等を定める告示, the
version applying from 2027-01-01, extracted from the Civil Aviation Bureau PDF
(https://safetyp.cab.mlit.go.jp/) by `scripts/generators/import_jp_air.py`. Notices are not protected
by copyright (著作権法 13 条). The IMDG Code and the IATA regulations are not
bundled.
