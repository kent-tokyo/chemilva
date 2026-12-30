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
| `Release.pypi-unchecked.cfg`: crates.io (cargo refuses an existing version) and npm (`scripts/release/check_npm_published.py` compares `gitHead`) do; PyPI uses `skip-existing: true` | **violated** |

Before the npm check, npm skipped any version it found, and the model was
violated through npm as well. PyPI is still open: after a partly failed run and
a moved tag, PyPI can keep wheels of the old commit while the GitHub Release
names the new one. PyPI records no commit, and wheels are rebuilt on a re-run, so
comparing hashes would also fail a legitimate recovery (`recover_tag`). Options
are to compare the PEP 740 attestation of each published file, or to put the
commit into the wheel. `run.sh` requires `Release.pypi-unchecked.cfg` to stay
violated until PyPI is closed too.
