# Chemilva

[![CI](https://github.com/kent-tokyo/chemilva/actions/workflows/ci.yml/badge.svg)](https://github.com/kent-tokyo/chemilva/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/kent-tokyo/chemilva/branch/master/graph/badge.svg)](https://app.codecov.io/github/kent-tokyo/chemilva)
[![crates.io](https://img.shields.io/crates/v/chemilva.svg)](https://crates.io/crates/chemilva)
[![docs.rs](https://docs.rs/chemilva/badge.svg)](https://docs.rs/chemilva)
[![Ask DeepWiki](https://img.shields.io/badge/Ask-DeepWiki-blue.svg)](https://deepwiki.com/kent-tokyo/chemilva)

[English](README.md) | **日本語** | [中文](README_zh.md)

Chemilva（ケミルヴァ）は、化学物質の法規制（化管法・安衛法など）、SDS（安全データシート）、GHS分類、混合物の情報をオフラインで点検する、Rust 製のオープンソースのライブラリ・コマンドラインツールです。Rust、Python、JavaScript から使えます。結果には必ず、出典、判定の基準日、未確認の事項が付きます。法令適合を保証するものではありません。

## はじめに

```bash
cargo add chemilva
```

```rust
use chemilva::regulatory::{Catalog, Identifier, Status};

let hit = Catalog::japan()?.lookup(
    &Identifier::Cas("71-43-2".into()), "JP", &"2026-12-27".parse()?,
)?;
assert_eq!(hit.status, Status::NeedsReview); // リストへの一致は、該当の確定ではない
```

```bash
cargo install chemilva-cli
chemilva regulatory --cas 71-43-2 --as-of 2026-12-27
```

コマンドは、一致したリストの項目、法令上の指定、出典を JSON で出力します。GHS 分類の検索、SDS の検証、混合物の評価の例は[ドキュメント](docs/chemilva/README.md)（英語）にあります。

Python 3.9 以降：

```bash
pip install chemilva
```

```python
from chemilva import regulatory

assert regulatory.lookup(cas="71-43-2", as_of="2026-12-27").status == "needs_review"
```

現在のバージョンは 0.14.0 です。変更点は [CHANGELOG](CHANGELOG.md) にあります。

## AIアシスタントから使う

PythonパッケージにはMCPサーバーが含まれます：`uvx --from chemilva chemilva-mcp`。[パッケージのREADME](crates/chemilva-py/README.md#mcp-server)を参照してください。ガイドとオンラインツールは [chemilva.com](https://chemilva.com/ja/) にあります。

## できること

| 分野 | 内容 | クレート |
|---|---|---|
| 法規制 | 日本の化管法、安衛法、化審法、毒劇法のリストを、出典と適用期間つきで同梱。EU、米国、中国、韓国は手元のファイルから取り込み | [`chemilva-regulatory`](crates/chemilva-regulatory/README.md) |
| 混合物 | 出典つきの規則による濃度のしきい値、群の合算、適用除外の評価 | [`chemilva-regulatory`](crates/chemilva-regulatory/README.md) |
| GHS | 公表された分類とラベル情報の検索と、出典ごとの比較 | [`chemilva-ghs`](crates/chemilva-ghs/README.md) |
| GHS 分類 | 成分の公表区分から、CLP の計算規則で混合物を分類（分類の決定ではない。データが足りない場合は「該当しない」とせず `undetermined`） | [`chemilva-classify`](crates/chemilva-classify/README.md) |
| 陸上運搬（日本） | 消防法の危険物：指定数量の倍数、危険等級、容器の注意表示、混載の可否（法令適合の判定ではない） | [`chemilva-transport`](crates/chemilva-transport/README.md) |
| SDS | 16 項目の構造化 JSON と整合性の検証 | [`chemilva-sds`](crates/chemilva-sds/README.md) |
| 厚労省形式の SDS | 作成、変換、検証、出力（選択制。変換には利用者が選ぶ LLM を使用） | [`chemilva-mhlw`](crates/chemilva-mhlw/README.md) |
| HS コード | HS 第 28・29・38 類と日本の統計品目番号の参照、検索、確認用の候補の提示（選択制） | [`chemilva-hs`](crates/chemilva-hs/README.md) |
| 化学名の解決 | IUPAC 名、日本語名、中国語名 ↔ SMILES（crates.io には未公開） | [`chemilva-resolver`](crates/chemilva-resolver/README_ja.md) |

`chemilva` は、法規制、GHS、SDS と、`classify`・`transport`・`hs` feature による分類、運搬、HS のクレートをまとめて再公開します。`chemilva-mhlw`、`chemilva-resolver`、[コマンドライン](crates/chemilva-cli/README.md)、[Python パッケージ](crates/chemilva-py/README.md)、[JavaScript パッケージ](crates/chemilva-wasm/README.md)は独立しています。

## Pure Rust

`chemilva` クレート（全 feature を含む）、`cargo install` で入る標準のコマンドライン、JavaScript パッケージは、C や C++ をコンパイルせず、外部プログラムも実行しません。化学構造の処理を含め、上の検索と点検は Rust で書かれています。

独立した部分と選択制の部分には、まだ例外があります。

| 部分 | Rust でないもの |
|---|---|
| 厚労省形式の SDS（`mhlw` feature。PyPI の Python パッケージにも含まれます） | HTTPS 通信の [`ring`](https://crates.io/crates/ring) は C とアセンブリを含みます。スキャンした PDF には `pdftoppm` コマンドが必要で、`pdftotext` と `tesseract` はインストールされていれば使います。`chemilva mhlw eval-corpus` は Python スクリプトを実行します |
| `chemilva-resolver` | 標準で有効な `inchi` feature は、IUPAC の InChI ライブラリ（C）をコンパイルします。無効にすれば pure Rust です |

## ドキュメント

- [ガイド](docs/guides/README_ja.md)（日本語）：CAS番号から法規制を調べる、混合物のGHS分類、SDSの検査、危険物の運搬、HSコード検索
- [概要と使用例](docs/chemilva/README.md)
- [同梱データの出典と利用条件](docs/chemilva/data-sources.md)
- [chematic からの移行](docs/chemilva/migration.md)、[sdsforge からの移行](docs/chemilva/sdsforge.md)
- [変更履歴](CHANGELOG.md)

分子構造や物性の計算は [chematic](https://github.com/kent-tokyo/chematic) が担当します。

## ライセンス

MIT OR Apache-2.0。同梱の公的データには別の利用条件があります（[第三者の権利表示](THIRD_PARTY_NOTICES.md)）。
