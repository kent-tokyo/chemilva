# 混合物のGHS分類を計算する（CLP・JIS Z 7252）

[English](ghs-mixture-classification.md) | **日本語**

成分の公表されたGHS区分と含有率から、混合物の分類をCLP（規則 (EC) No 1272/2008 附属書I）または JIS Z 7252 の計算規則で求めます。オフラインで動きます。

次の内容を `mix.json` に保存します。

```json
{"id": "cleaner", "complete": true, "components": [
  {"id": "solvent", "basis": "mass_percent", "concentration": {"min": "10", "max": "10"},
   "classifications": {"carcinogenicity": "Category 2"}},
  {"id": "water", "basis": "mass_percent", "concentration": {"min": "90", "max": "90"},
   "classifications": {"carcinogenicity": "Not classified"}}
]}
```

```bash
chemilva classify mix.json                  # CLP calculation rules
chemilva classify mix.json --rule-book jis  # JIS Z 7252:2019
```

`carcinogenicity`（発がん性）は区分2の `classified` になり、根拠の規定（Annex I 3.6.3.1、表3.6.2）、しきい値、計算に入った成分が示されます。成分のデータがない有害性は、「区分に該当しない」ではなく `undetermined`（`unknown_components`）です。

## 限界

これは分類の**決定ではありません**。混合物そのものの試験、橋渡し原則、専門家の判断は優先されるべきもので、ここでは適用しません。物理化学的危険性は `requires_testing` に列挙するだけです。対応する規則は [`chemilva-classify`](../../crates/chemilva-classify/README.md)（英語）を参照してください。

2つのルールの違い：[JIS と CLP](../jis-clp-differences_ja.md)

別の実装との比較結果：[比較結果](../accuracy_ja.md)

[ガイド一覧](README_ja.md)
