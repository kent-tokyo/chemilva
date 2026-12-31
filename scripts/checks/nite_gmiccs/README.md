# Comparison with NITE-Gmiccs

[NITE-Gmiccs](https://www.ghs.nite.go.jp/) classifies mixtures by JIS Z 7252. This
directory prepares a comparison with it; **it has not been run**.

1. `python3 sheet.py make ../../../target/release/chemilva > sheet.csv` writes one row
   per case of [`validation/jis-mixtures/cases.json`](../../../validation/jis-mixtures/cases.json)
   (50 boundary compositions whose expected categories were derived by hand from the
   tables of the Ministry of Health, Labour and Welfare's document on JIS Z 7252).
2. Enter each mixture in NITE-Gmiccs and write its category in `gmiccs_result`.
3. `python3 sheet.py compare sheet.csv` lists the differences.

NITE's terms of use require its permission to reproduce its pages and results
(<https://www.nite.go.jp/homepage/policy.html>). The filled sheet, and any
figure taken from it, is therefore not part of this repository until NITE agrees.
The cases and the hand-derived expectations are ours and can be shared.
