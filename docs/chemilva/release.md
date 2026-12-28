# Releasing Chemilva

Before publishing:

1. Licences of the code, and the redistribution terms of every bundled file in
   [data sources](data-sources.md).
2. `cargo package` of all eight crates from a clean checkout:

```bash
cargo package -p chemilva-core -p chemilva-regulatory -p chemilva-ghs -p chemilva-sds -p chemilva-hs -p chemilva-mhlw -p chemilva -p chemilva-cli
```

Publish order (each needs the previous ones on the registry):
`chemilva-core`, `chemilva-regulatory`, `chemilva-ghs`, `chemilva-sds`,
`chemilva-hs`, `chemilva-mhlw`, `chemilva`, `chemilva-cli`.

When a crate changes after publication, bump its version and the requirement in
every crate that depends on it. The chematic facades (`chematic-regulatory`,
`-ghs`, `-sds`) and `chematic-cli` depend on the published crates, so a breaking
change here needs a chematic change too.

`chemilva-pybind` and `chemilva-py` are not published to crates.io.
`chemilva-resolver` has its own version and is not published yet.

Pushing a `chemilva-vX.Y.Z` tag runs `publish-chemilva-pypi.yml`, which builds
the wheels (with `chemilva.mhlw`) and the sdist and uploads them by PyPI trusted
publishing.

**Before the first tag in this repository**, change the PyPI trusted publisher
of the project `chemilva` from repository `kent-tokyo/chematic` to
`kent-tokyo/chemilva` (workflow `publish-chemilva-pypi.yml`, environment
`pypi`). Until then the upload is refused.
