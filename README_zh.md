# Chemilva

[![CI](https://github.com/kent-tokyo/chemilva/actions/workflows/ci.yml/badge.svg)](https://github.com/kent-tokyo/chemilva/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/kent-tokyo/chemilva/branch/master/graph/badge.svg)](https://app.codecov.io/github/kent-tokyo/chemilva)
[![crates.io](https://img.shields.io/crates/v/chemilva.svg)](https://crates.io/crates/chemilva)
[![docs.rs](https://docs.rs/chemilva/badge.svg)](https://docs.rs/chemilva)
[![Ask DeepWiki](https://img.shields.io/badge/Ask-DeepWiki-blue.svg)](https://deepwiki.com/kent-tokyo/chemilva)

[English](README.md) | [日本語](README_ja.md) | **中文**

Chemilva 是一个用 Rust 编写的开源库和命令行工具，离线检查化学品法规、安全数据表（SDS）、GHS 分类和混合物信息，可在 Rust、Python 和 JavaScript 中使用。每个结果都附带来源、基准日期和尚未确认的事项。它不保证法规符合性。

## 快速开始

```bash
cargo add chemilva
```

```rust
use chemilva::regulatory::{Catalog, Identifier, Status};

let hit = Catalog::japan()?.lookup(
    &Identifier::Cas("71-43-2".into()), "JP", &"2026-12-27".parse()?,
)?;
assert_eq!(hit.status, Status::NeedsReview); // 命中清单并不等于判定结论
```

```bash
cargo install chemilva-cli
chemilva regulatory --cas 71-43-2 --as-of 2026-12-27
```

该命令以 JSON 输出匹配的清单条目、法定指定和来源。GHS 分类查询、SDS 校验和混合物评估的示例见[文档](docs/chemilva/README.md)（英文）。

Python 3.9 及以上：

```bash
pip install chemilva
```

```python
from chemilva import regulatory

assert regulatory.lookup(cas="71-43-2", as_of="2026-12-27").status == "needs_review"
```

当前版本为 0.14.0。变更内容见 [CHANGELOG](CHANGELOG.md)。

## 在 AI 助手中使用

Python 包内含 MCP 服务器：`uvx --from chemilva chemilva-mcp`。请参阅[包的 README](crates/chemilva-py/README.md#mcp-server)。指南和在线工具见 [chemilva.com](https://chemilva.com/zh/)。

## 功能

| 领域 | 内容 | Crate |
|---|---|---|
| 法规 | 内置日本化管法、安卫法、化审法、毒剧法清单，附来源和适用期间；欧盟、美国、中国、韩国通过本地文件导入 | [`chemilva-regulatory`](crates/chemilva-regulatory/README.md) |
| 混合物 | 依据有来源的规则评估浓度阈值、组别合计和豁免 | [`chemilva-regulatory`](crates/chemilva-regulatory/README.md) |
| GHS | 查询已公布的分类和标签信息，并按来源比较 | [`chemilva-ghs`](crates/chemilva-ghs/README.md) |
| GHS 分类 | 依据成分已公布的类别，按 CLP 计算规则对混合物分类（不是分类决定；数据不足时返回 `undetermined`，绝不当作“不分类”） | [`chemilva-classify`](crates/chemilva-classify/README.md) |
| 公路运输（日本） | 消防法危险物：指定数量倍数、危险等级、容器警示、混装限制（不是合规判定） | [`chemilva-transport`](crates/chemilva-transport/README.md) |
| SDS | 16 部分结构化 JSON 与一致性校验 | [`chemilva-sds`](crates/chemilva-sds/README.md) |
| 日本厚生劳动省格式 SDS | 生成、转换、校验和输出（可选；转换使用您选择的 LLM） | [`chemilva-mhlw`](crates/chemilva-mhlw/README.md) |
| HS 编码 | HS 第 28、29、38 章及日本统计品目编号的查询、检索和供审核的候选（可选） | [`chemilva-hs`](crates/chemilva-hs/README.md) |
| 化学名称解析 | IUPAC、日文、中文名称 ↔ SMILES（尚未发布到 crates.io） | [`chemilva-resolver`](crates/chemilva-resolver/README_zh.md) |

`chemilva` 统一再导出法规、GHS、SDS 以及（`classify`、`transport`、`hs` feature）分类、运输和 HS 各 crate。`chemilva-mhlw`、`chemilva-resolver`、[命令行](crates/chemilva-cli/README.md)、[Python 包](crates/chemilva-py/README.md)和 [JavaScript 包](crates/chemilva-wasm/README.md)是独立的。

## 纯 Rust

`chemilva` crate（含全部 feature）、用 `cargo install` 安装的默认命令行和 JavaScript 包不编译任何 C 或 C++ 代码，也不运行外部程序。上述查询和检查（包括化学结构处理）均由 Rust 实现。

独立和可选的部分目前仍有例外：

| 部分 | 非 Rust 的内容 |
|---|---|
| 日本厚生劳动省格式 SDS（`mhlw` feature，PyPI 上的 Python 包也包含它） | 用于 HTTPS 的 [`ring`](https://crates.io/crates/ring) 含有 C 和汇编代码。扫描版 PDF 需要 `pdftoppm` 命令；如已安装 `pdftotext` 和 `tesseract`，也会使用它们。`chemilva mhlw eval-corpus` 会运行 Python 脚本 |
| `chemilva-resolver` | 默认启用的 `inchi` feature 会编译 IUPAC 的 InChI C 库。关闭后即为纯 Rust |

## 文档

- [指南](docs/guides/README.md)（英文，另有[日文版](docs/guides/README_ja.md)）：按 CAS 号查询日本法规、混合物 GHS 分类、SDS 校验、危险货物运输、HS 编码检索
- [概述与示例](docs/chemilva/README.md)
- [内置数据的来源与使用条款](docs/chemilva/data-sources.md)
- [从 chematic 迁移](docs/chemilva/migration.md)、[从 sdsforge 迁移](docs/chemilva/sdsforge.md)
- [更新日志](CHANGELOG.md)

分子结构和性质计算由 [chematic](https://github.com/kent-tokyo/chematic) 负责。

## 许可证

MIT OR Apache-2.0。内置公共数据适用各自的条款（[第三方声明](THIRD_PARTY_NOTICES.md)）。
