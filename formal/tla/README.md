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
| `Release.cfg`: every channel fails when its registry already holds the version from another commit | holds |
| `Release.today.cfg`: only crates.io does (cargo refuses an existing version); PyPI uses `skip-existing: true` and npm skips a version that `npm view` finds | **violated** |

So today, after a partly failed run and a moved tag, a registry can keep a
build of the old commit while the GitHub Release names the new one. This is a
gap in the release procedure, not a bug found in the library. Closing it needs
a check of the published content in the two workflows, such as the one
chematic uses (`scripts/release/check_npm_published.py`); that is a separate
change, not made here. `run.sh` requires `Release.today.cfg` to stay violated
until then; when the workflows are fixed, switch that line to `ok`.
