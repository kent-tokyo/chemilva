# 化学品のHSコード・統計品目番号を検索する（第28・29・38類）

[English](hs-code-search.md) | **日本語**

HS第28・29・38類のHSコードと日本の9桁の統計品目番号を、日本語や英語でオフライン検索します。

```bash
chemilva hs search methanol --as-of 2026-12-28
chemilva hs search メタノール --as-of 2026-12-28
chemilva hs lookup 290511 --as-of 2026-12-28
```

`methanol` は号 2905.11 と統計品目番号 290511000 を、上位の項とともに返します。`lookup` はコードと上位の分類を表示します。`chemilva hs suggest` は JSON の製品情報から候補を提示します。

## 限界

分類の決定ではありません。候補は税関の教示ではないので、確定には税関に照会してください。他の類は `out_of_scope` になります。出典と精度の実測は [`chemilva-hs`](../../crates/chemilva-hs/README.md)（英語）を参照してください。

[ガイド一覧](README_ja.md)
