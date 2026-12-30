# TLA+ models

Status: **experimental**. Not part of the Cargo workspace, not a required CI
check, not a shipped package.

[TLC](https://github.com/tlaplus/tlaplus) checks every reachable state of a
small instance. The model is for steps that can fail part way, be repeated or
run at the same time.

| Model | What it describes | Property |
| --- | --- | --- |
| [`Release.tla`](Release.tla) | Publishing a `chemilva-vX.Y.Z` release to crates.io, PyPI and npm, then the GitHub Release, with failed jobs, re-runs and a moved tag | A GitHub Release means every registry holds a build of the released commit |

Run with `formal/tla/run.sh` (Java; the TLC jar is downloaded and checksum
verified).

## What a run means

The model is written by hand from the workflows and `docs/chemilva/release.md`.
TLC shows that the property holds in the model for two commits and three runs.
It does not check the workflows against the model; a change to them needs a
matching change here.

## Finding

| Configuration | Result |
| --- | --- |
| `Release.cfg`: every channel fails when its registry already holds the version from another commit (the workflows now) | holds |
| `Release.before-checks.cfg`: only crates.io does (cargo refuses an existing version); PyPI skipped existing files and npm skipped any version `npm view` found (the workflows before) | **violated** |

After a partly failed run and a moved tag, PyPI or npm could keep a build of
the old commit while the GitHub Release names the new one. npm now compares the
`gitHead` of the package (`scripts/release/check_npm_published.py`) and PyPI
the commit in the attestation of each file it already holds
(`scripts/release/check_pypi_published.py`); either fails the job instead of
skipping. `run.sh` requires `Release.before-checks.cfg` to stay violated, so
the model keeps finding the gap it was written for.

The models are of the procedure; the scripts are tested separately
(`scripts/tests`), and the workflows themselves run only on a release.
