# Changelog

`chemilva-resolver` has [its own changelog](crates/chemilva-resolver/CHANGELOG.md).

## [Unreleased]

### Added

- `chemilva mhlw` reads CSV, TSV, Markdown, ODS, XLSB, DOCM, RTF, ODT, PPTX and
  scanned images (PNG, JPEG, TIFF; needs `tesseract`), and text files in
  Shift_JIS and other non-UTF-8 encodings.
- `chemilva mhlw render --to` also writes Markdown, plain text and XLSX.
- `to-json --input-dir` now converts every readable format, including TXT,
  Markdown and HTML files, which sends them to the chosen LLM provider.

### Changed

- Chemilva is developed in this repository. Versions up to 0.1.0 were released
  from [kent-tokyo/chematic](https://github.com/kent-tokyo/chematic), commit
  `d59098a0`. The crates, their APIs, the commands and the Python package are
  unchanged.
- The name resolver that was at the root of this repository is now the
  `crates/chemilva-resolver` workspace member.
- Internal refactoring of the regulatory, GHS, SDS and command-line code. No
  change in behaviour or public API.
- `chemilva-mhlw` draws PDF fields as tables (harumi 1.37.0, including fonts
  with CFF outlines), and labels HTML and PDF fields in the output language.
- Equal measured values in different units now count as conflicting evidence,
  and only percentages are added up to the concentration total.

- `chemilva-mhlw` reads spreadsheets with elixcee instead of calamine and needs
  Rust 1.95. A time in an `.ods` file is written `hh:mm:ss`, and a chart sheet in
  an `.xls` file no longer repeats another sheet's values.

### Fixed

- DOCX input reads table rows, tabs, line breaks and tracked insertions.
- URL input refuses error and redirect responses; URL and PDF vision results are
  normalized like file input.
- `render --to docx` keeps the requested `--lang`.
- A template with an unclosed `{{` no longer loses the rest of the document.

## [0.1.0] - 2026-12-28

- First release: the SDS, GHS, regulation and mixture code of chematic as
  independent `chemilva-*` crates, a `chemilva` command and Python package, and
  per-area SDS diagnostics.
- Opt-in `chemilva-mhlw` crate and `chemilva mhlw` commands: MHLW-format SDS
  generation, conversion, validation and rendering ported from sdsforge.
