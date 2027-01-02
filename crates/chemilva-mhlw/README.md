# chemilva-mhlw

Generate, convert, validate and render SDS documents in the Japanese MHLW data
exchange format. Ported from [`sdsforge-core`](https://github.com/kent-tokyo/sdsforge)
0.6.0 (commit `8c4d441`). It does not decide legal compliance or a product
classification; review every generated or extracted document.

This is a different document model from `chemilva-sds`: `SdsRoot` here follows
the MHLW item definitions, and the two validators are independent.

It needs Rust 1.95 (the rest of Chemilva needs 1.88).

## File formats

| Direction | Formats |
|---|---|
| Read | PDF; DOCX, DOCM, ODT, RTF, PPTX; XLSX, XLS, XLSM, XLSB, ODS, CSV, TSV; TXT, Markdown, HTML, URL; PNG, JPEG, TIFF |
| Write | MHLW JSON, DOCX, HTML, PDF, Markdown, plain text, XLSX |

Text, CSV and HTML files may use UTF-8, UTF-16 with a byte order mark,
Shift_JIS, EUC-JP, ISO-2022-JP, GBK, Big5 or EUC-KR. The encoding is guessed
when the file is not UTF-8. Images and scanned PDFs are read by OCR, see
[below](#scanned-documents). RTF text is decoded with the document's
code page; per-font character sets are not read. PPTX speaker notes and legacy
`.doc` files are not read.

## Scanned documents

Scans are read with [mojifolia](https://github.com/kent-tokyo/mojifolia), which is
built in. Scanned PDFs also need the `pdftoppm` command (Poppler).

```sh
chemilva mhlw extract-text --input scan.pdf
```

The first scan downloads the recognition models (about 44 MB, Apache-2.0) from
Hugging Face, checks them and keeps them in the cache directory of the user. Later
scans need no network. No part of the document is sent.

If `tesseract` is installed with its `jpn` and `eng` data, it reads TIFF files and
the pages that mojifolia cannot read, such as when the models cannot be downloaded.

| `CHEMILVA_MOJIFOLIA_MODELS` | Effect |
|---|---|
| not set | the downloaded models |
| path of a mojifolia model manifest | those models, without any download. See the [offline install](https://github.com/kent-tokyo/mojifolia/blob/HEAD/docs/models.md#offline-install) |
| `off` | only `tesseract`, without any download |

On 20 composition pages of published SDSs turned into scans, 121 of 121 CAS numbers
came out with mojifolia and 110 with Tesseract
([method](../../validation/sds-extraction/README.md#scanned-pdfs-from-end-to-end)).
Check recognised text against the document.

## What uses the network

| Function | Sends |
|---|---|
| LLM conversion and `assist` | the source document's content to the chosen LLM provider |
| URL input | a request to that URL |
| CAS enrichment | CAS numbers only, to PubChem |
| First OCR of a scan | a download request for the models, to Hugging Face |

Validation, generation without enrichment, rendering and text extraction from
local files run offline, apart from that first OCR.

## Differences from sdsforge-core

- The `chematic-normalization` feature and `ChematicNormalizer` are not ported.
  `ChemicalNormalizer` and `UnavailableNormalizer` remain.
- PDF rendering needs a system CJK font (Hiragino or Arial Unicode on macOS,
  Meiryo on Windows, Noto Sans CJK or IPA Gothic on Linux). Fields are drawn as
  tables by `harumi`.
## Source

`SdsRoot` and the related types were generated from the item-definition workbook
of the Japanese Ministry of Health, Labour and Welfare's SDS data exchange
format, and then edited. 出典：厚生労働省ホームページ (<https://www.mhlw.go.jp/>),
used under the [Public Data License 1.0](https://www.mhlw.go.jp/chosakuken/index.html).
This library is not made or endorsed by the Ministry.
