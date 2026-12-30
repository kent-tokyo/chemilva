# Releasing Chemilva

Before publishing:

1. Licences of the code, and the redistribution terms of every bundled file in
   [data sources](data-sources.md).
2. `cargo package` of all ten crates from a clean checkout:

```bash
cargo package -p chemilva-core -p chemilva-regulatory -p chemilva-ghs -p chemilva-classify -p chemilva-transport -p chemilva-sds -p chemilva-hs -p chemilva-mhlw -p chemilva -p chemilva-cli
```

Publish order (each needs the previous ones on the registry):
`chemilva-core`, `chemilva-regulatory`, `chemilva-ghs`, `chemilva-classify`, `chemilva-transport`,
`chemilva-sds`,
`chemilva-hs`, `chemilva-mhlw`, `chemilva`, `chemilva-cli`.

When a crate changes after publication, bump its version and the requirement in
every crate that depends on it. The chematic facades (`chematic-regulatory`,
`-ghs`, `-sds`) and `chematic-cli` depend on the published crates, so a breaking
change here needs a chematic change too.

`chemilva-pybind`, `chemilva-py` and `chemilva-wasm` are not published to crates.io.
`chemilva-resolver` has its own version and is not published yet.

Pushing a `chemilva-vX.Y.Z` tag runs `publish-chemilva-pypi.yml`, which builds
the wheels (with `chemilva.mhlw`) and the sdist and uploads them by PyPI trusted
publishing. The publisher registered on PyPI is repository `kent-tokyo/chemilva`,
workflow `publish-chemilva-pypi.yml`, environment `pypi`. Running the workflow by
hand builds everything without publishing. If a tag's upload failed, run it by
hand from `master` with `recover_tag` set to that tag.

The same tag runs `publish-chemilva-npm.yml`, which builds `@kent-tokyo/chemilva`
from `crates/chemilva-wasm`, tests it and publishes it by npm trusted publishing
(repository `kent-tokyo/chemilva`, workflow `publish-chemilva-npm.yml`,
environment `npm`). The publisher is registered, so nothing is done by hand.

A re-run of the npm publish job skips a version only when the published package
records the commit being released (`gitHead`, written by `build_npm.sh`); a
version from another commit, or one without a recorded commit, fails the job
instead of being skipped (`scripts/release/check_npm_published.py`). PyPI still
skips existing files without comparing them (see `formal/tla/README.md`), so
after a partly failed run and a moved tag, check the files on PyPI by hand.
