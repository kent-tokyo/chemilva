# Third-party notices

Chemilva's code is dual-licensed under MIT OR Apache-2.0 (`LICENSE-MIT`,
`LICENSE-APACHE`). The bundled public data has separate terms, listed here. Data
processed before the move from the chematic repository says "edited by chematic".

## NITE-CHRIP Japanese regulatory list

`crates/chemilva-regulatory/data/` retains the NITE-CHRIP 化管法 Excel list
retrieved 2026-12-27 and JSON edited by chematic. Source and Excel terms:
https://www.nite.go.jp/chem/prtr/msds/msmate.html . Copying, commercial use
and adaptation are permitted with attribution and disclosure of edits.
The data are not created or endorsed by NITE, and are supplied without
accuracy or liability guarantees. The source data terms are separate from
the code license. Transformation details and source hash are in the
[crate README](crates/chemilva-regulatory/README.md) and each lookup result.
CAS RN is a registered trademark of the American Chemical Society.

## GHS statement wording

`crates/chemilva-ghs/data/statements.json` holds statement texts, signal words
and SDS headings extracted from Regulation (EC) No 1272/2008 (consolidated
2025-09-01) and Regulation (EU) 2020/878, © European Union, reusable with
attribution under Commission Decision 2011/833/EU
(https://eur-lex.europa.eu/content/legal-notice/legal-notice.html). Only the
texts published in the Official Journal are authentic. The Japanese statements
are extracted from the provisional translation of UN GHS Rev.7 annex 3 on the
MHLW website, under the Public Data License 1.0: 出典：厚生労働省ホームページ
（https://www.mhlw.go.jp/bunya/roudoukijun/anzeneisei55/）を加工して作成.
The Japanese SDS section titles are those of JIS Z 7253:2019 as listed in an
MHLW document (https://www.mhlw.go.jp/content/11201000/001266476.pdf) and, for
recognising a language, in annex 4 of the same translation; no other text of the
standard is included.
The Korean texts are extracted from the Ministry of Employment and Labor notice
on the National Law Information Center (https://www.law.go.kr/; notices are not
protected works under Copyright Act article 7). The Traditional Chinese texts are
extracted from the UN GHS annexes published by Taiwan's Occupational Safety and
Health Administration (https://ghs.osha.gov.tw/, © 勞動部職業安全衛生署),
reproduced with attribution. Not created or endorsed by the publishers. URLs and
SHA-256 hashes are in the file.

## Japan Customs tariff tables

`crates/chemilva-hs/data/` holds code and description columns extracted from
the Japan Customs import tariff (2026-12-03, Japanese and English) and export
statistical schedule (2026-01-01), chapters 28, 29 and 38, retrieved
2026-12-28 and reformatted by chematic. Reused under the Public Data License 1.0:
https://www.customs.go.jp/kyotsu/rules.htm . 出典：税関ホームページ
(https://www.customs.go.jp/) を加工して作成. Not created or endorsed by Japan
Customs. Page URLs and SHA-256 hashes are in each file.

## MHLW and e-Gov regulatory sources

`crates/chemilva-regulatory/data/registry/` archives the MHLW ISHL workbook
updated 2026-06-05 and e-Gov JSON legal-text editions of the CSCL Enforcement
Order, Poisonous and Deleterious Substances Control Act and Designation Order.
Retrieved 2026-12-27, processed by chematic, not endorsed by the publishers.
Original file hashes, source/terms URLs and transformation disclosures are
included in the derived snapshots. Sources are attributed to the Ministry of
Health, Labour and Welfare and the Digital Agency/e-Gov. Their public content
reuse terms are separate from this repository's code license:
https://www.mhlw.go.jp/chosakuken/index.html and https://laws.e-gov.go.jp/terms .
Legal definitions and conditions are retained; no CAS mappings are inferred
from e-Gov statutory text. Details: `crates/chemilva-regulatory/README.md`.

## MHLW ISHL obligation lists

The same directory archives MHLW's workbooks for concentration standard values
(updated 2026-12-10), carcinogens with 30-year work records (2026-06-05) and
skin-hazardous chemicals (2026-04-01), retrieved 2026-12-28 from
https://www.mhlw.go.jp/stf/seisakunitsuite/bunya/0000099121_00005.html and
converted to JSON by chemilva. 出典：厚生労働省ホームページを加工して作成.
Terms: https://www.mhlw.go.jp/chosakuken/index.html . Not endorsed by MHLW.

## e-Gov PRTR/SDS mixture product rules

`crates/chemilva-regulatory/data/mixture/` archives official e-Gov PRTR Act
and enforcement-order JSON plus independently transformed product screening
rules. Source: https://laws.e-gov.go.jp/ . Reuse follows the site's PDL1 terms
at https://laws.e-gov.go.jp/terms . Each rule retains statutory references,
raw conditions, effective dates and source attribution/hashes. The transformed
rules are edited by chematic, not created or endorsed by the Digital Agency;
they do not provide legal-compliance assurance or infer chemical membership.

## NITE GHS import tooling

`chemilva-ghs` comes with independently written acquisition and local import
code, without NITE GHS source files or a transformed database. Callers must
review the [GHS terms](https://www.chem-info.nite.go.jp/chem/ghs/ghs_nite_download.html)
and [general NITE policy](https://www.nite.go.jp/homepage/policy.html) for their
use, including any permission needed for redistribution. The code license
conveys no rights in acquired data. Local outputs preserve source attribution,
terms, hashes and processing disclosure; NITE does not endorse the output.

## International chemical-source adapters

`international_sources` under `scripts/generators/` contains original import
code, without foreign source PDFs, workbooks, ZIPs or converted databases.
Inputs remain caller-local. See `docs/reference/international-regulatory-sources.md`
for official publisher URLs, source rights, edition scope and processing notes.
The code license is not a data license. Source-dependent CAS/EC/KE/accession or
serial identifiers are retained only from caller-provided official artifacts;
no source databases or proprietary chemical identities are reconstructed.

## MHLW SDS data exchange format

`crates/chemilva-mhlw/src/schema/generated.rs` was generated from the item
definitions of the MHLW SDS data exchange format. Terms and attribution are in
the [crate README](crates/chemilva-mhlw/README.md).

## IUPAC InChI library

Builds of `chemilva-resolver` with its default `inchi` feature link the IUPAC
InChI library 1.07.5 (MIT License, Copyright (c) 2024 InChI Project),
compiled from the sources in the `chematic-inchi` crate. The other packages do
not contain it.
