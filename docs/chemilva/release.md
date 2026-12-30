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

After the PyPI upload it starts `publish-chemilva-mcp.yml`, which publishes
`packages/chemilva-mcp` to PyPI as `chemilva-mcp` at the same version and lists it
on the MCP Registry as `io.github.kent-tokyo/chemilva`. The version in that
package is filled in by the workflow, so nothing is bumped by hand. Its PyPI
publisher is repository `kent-tokyo/chemilva`, workflow
`publish-chemilva-mcp.yml`, environment `pypi`. It can be run by hand from
`master` for a version of `chemilva` that is already on PyPI.

A re-run skips an already published version only when it is from the commit
being released, and fails otherwise. npm: the package records its commit as
`gitHead` (written by `build_npm.sh`; `scripts/release/check_npm_published.py`).
PyPI: each file already there must have an attestation naming the commit
(`scripts/release/check_pypi_published.py`, before the upload). A version
published before these checks has no recorded commit and cannot be re-run. A file uploaded by a `recover_tag` run is attested with the commit of the branch the run was started from, not the tag's, so a second recovery over it fails; check such files by hand.
