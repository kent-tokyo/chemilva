# SDS（安全データシート）のJSONを検査する

[English](validate-sds-json.md) | **日本語**

16項目の構造化JSONで書いた SDS（安全データシート）について、項目の欠落や順序、組成の不整合、根拠のない記述などをオフラインで点検します。SDSの文章は作成しません。

例 [`synthetic-sds.json`](../../tests/chemilva/inputs/synthetic-sds.json) を `sds.json` として保存して使えます。

```bash
chemilva sds sds.json              # overall consistency report
chemilva sds sds.json --detailed   # per area; exit 0 passed, 1 failed, 3 needs review
chemilva sds sds.json --screen --as-of 2026-12-27   # also check components against Japan's lists
```

結果には `status`（`passed`、`needs_review`、`failed`）、`checks` に検査ごとの結果、`issues` に問題の場所が入ります。例は法規制の記載がないため `needs_review` になります。16番目の項目を消したファイルは `failed`（`section_sequence`）になります。

## 関連

- 厚生労働省のSDS情報交換形式：`--from-mhlw` と `--to-mhlw`、または [`chemilva-mhlw`](../../crates/chemilva-mhlw/README.md)
- 版の比較：`chemilva sds old.json --compare new.json`
- 文書モデル：[`chemilva-sds`](../../crates/chemilva-sds/README.md)（英語）

検査を通っても、法的に十分であることや記載内容が正しいことは示されません。

[ガイド一覧](README_ja.md)
