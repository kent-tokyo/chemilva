# Changelog

`chemilva-resolver` has [its own changelog](crates/chemilva-resolver/CHANGELOG.md).

## [Unreleased]

### Changed

- Chemilva is developed in this repository. Versions up to 0.1.0 were released
  from [kent-tokyo/chematic](https://github.com/kent-tokyo/chematic), commit
  `d59098a0`. The crates, their APIs, the commands and the Python package are
  unchanged.
- The name resolver that was at the root of this repository is now the
  `crates/chemilva-resolver` workspace member.
- Internal refactoring of the regulatory, GHS, SDS and command-line code. No
  change in behaviour or public API.

## [0.1.0] - 2026-12-28

- First release: the SDS, GHS, regulation and mixture code of chematic as
  independent `chemilva-*` crates, a `chemilva` command and Python package, and
  per-area SDS diagnostics.
- Opt-in `chemilva-mhlw` crate and `chemilva mhlw` commands: MHLW-format SDS
  generation, conversion, validation and rendering ported from sdsforge.
