# CAS番号から日本の化学物質規制を調べる（化管法・安衛法など）

[English](japan-chemical-regulation-by-cas.md) | **日本語**

CAS番号を、同梱された日本の法規制リスト（化管法、安衛法など）とオフラインで照合します。一致した結果には、出典、適用日、評価していない事項が付きます。

## コマンドライン

```bash
cargo install chemilva-cli
chemilva regulatory --cas 71-43-2 --as-of 2026-12-27
chemilva regulatory --cas 108-10-1 --law jp_ishl --as-of 2027-04-01 --lang ja
```

1つ目は化管法（PRTR・SDS制度）の一覧との照合です。`--law` で別の法令を選びます（例：`jp_ishl` は安衛法のラベル・SDS対象物質）。出力は JSON です。ベンゼンでは `status` が `needs_review`、`matches` に区分（特定第一種、管理番号400）と NITE-CHRIP の出典が入ります。

## Python

```python
from chemilva import regulatory

assert regulatory.lookup(cas="71-43-2", as_of="2026-12-27").status == "needs_review"
```

## 結果の読み方

一覧への一致は、製品にその法律が適用されるという判定**ではありません**。裾切値（含有率のしきい値）や適用除外などの条件は、照合では判断しません（`reasons` に示されます）。一致しないことも、規制対象外の証明ではありません。混合物のしきい値は [`chemilva-regulatory`](../../crates/chemilva-regulatory/README.md#mixtures-and-reviewed-applicability-rules)（英語）、データと利用条件は[データの出典](../chemilva/data-sources.md)（英語）を参照してください。

[ガイド一覧](README_ja.md)
