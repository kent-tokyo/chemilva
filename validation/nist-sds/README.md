# Real safety data sheets: NIST reference materials

Mixtures described in public safety data sheets (SDSs) of NIST Standard
Reference Materials, classified with `chemilva-classify` and compared with the
health classification the SDS states.

The rules below were written, and committed, **before** the classifier was run on
any of these SDSs. The SDSs had been read for their layout.

## Which SDSs are used

1. Pool: every PDF found at `https://tsapps.nist.gov/srmext/msds/<number>-MSDS.pdf`
   for the numbers 869, 870, 1489-1499, 1580-1599, 1614-1619, 1660-1699, 1828-1849,
   2255-2279, 2284-2299, 2607-2779, 2890-2900, 3060-3090, 3101-3199, 8509 and 8510
   (3170-3179 not tried), each without a suffix and with `a` and `b`.
2. Used when all of these hold; nothing is dropped after its result is seen:
   - section 2 states a "Classification" with a "Health Hazard" line;
   - section 3 lists at least two components with a CAS number and a number
     (or range, bound, or "balance") as concentration;
   - it is a liquid or a solid (the gas SDSs give mass percent, the rules need
     volume percent);
   - the minimum concentrations add up to at most 110 % (above that the table lists
     constituents of a listed component as well);
   - at least one component has an entry in CLP Annex VI.

## Where ingredient classes come from

CLP Annex VI, table 3 (consolidated PDF), by CAS number. A substance without its own
number uses the group entry (for example "lead compounds") named in the script.
Annex VI is a list of *harmonised* classes: a class it does not list is not a
statement that the substance is harmless. So every SDS is run twice:

- `strict`: a class Annex VI does not list is unknown;
- `as listed`: a class Annex VI does not list counts as "not classified" for a substance
  that has an entry. This is an assumption, not a fact. A substance without an entry
  stays unknown in both.

Specific concentration limits are taken from the same row (the "Specific Conc.
Limits" column) and passed to the classifier, which applies them in place of the
generic limits of the categories they name. Water counts as "not classified" in both. The additivity approach is switched off for
nitric, hydrochloric, hydrofluoric, sulfuric, perchloric and hydrobromic acid and for
sodium, potassium and ammonium hydroxide (CLP 3.2.3.3.4).

## What is compared

Acute toxicity (oral, dermal, inhalation), skin, eye, respiratory and skin sensitisation,
mutagenicity, carcinogenicity, reproductive toxicity, STOT single (categories 1 and 2) and
repeated exposure, aspiration. A class the SDS does not name counts as "not classified".
Categories are compared by their digit. The US rules (HCS 2012) do not cover
environmental hazards, and the classifier does not derive STOT single category 3, so
neither is compared. Each pair is `same`, `chemilva more severe`, `chemilva less severe`,
`held` (undetermined) or `refused`, and each difference is given a reason.

The SDS is not the truth: it follows the US rules and NIST's own reading of the
ingredient data. A difference shows where to look, not which side is wrong.

## Reproduce it

```
python3 scripts/generators/acquire_international_regulatory.py eu-clp-annex6-pdf --output clp-annex6.pdf
python3 scripts/generators/import_international_regulatory.py eu-clp-annex6-pdf clp-annex6.pdf \
    --retrieved-on YYYY-MM-DD --rights-reviewed --output annex6.json
# download the SDSs of the pool into sds/ (one request each, no bulk crawl)
python3 validation/nist-sds/compare.py extract sds annex6.json > validation/nist-sds/cases.json
cargo build --release -p chemilva-cli
python3 validation/nist-sds/compare.py run target/release/chemilva \
    --check validation/results/nist-sds-comparison.json
```

`run` needs only `cases.json`, which keeps each SDS's extracted values with its
SHA-256; CI runs it. `extract` needs the PDFs and `pdftotext`.
