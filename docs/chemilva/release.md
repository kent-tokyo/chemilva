# Releasing Chemilva

Before publishing:

1. Licences of the code, and the redistribution terms of every bundled file in
   [data sources](data-sources.md).
2. `cargo package` of all nine crates from a clean checkout:

```bash
cargo package -p chemilva-core -p chemilva-regulatory -p chemilva-ghs -p chemilva-classify -p chemilva-sds -p chemilva-hs -p chemilva-mhlw -p chemilva -p chemilva-cli
```

Publish order (each needs the previous ones on the registry):
`chemilva-core`, `chemilva-regulatory`, `chemilva-ghs`, `chemilva-classify`, `chemilva-sds`,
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
hand builds everything without publishing.

The same tag runs `publish-chemilva-npm.yml`, which builds `@kent-tokyo/chemilva`
from `crates/chemilva-wasm`, tests it and publishes it by npm trusted publishing
(repository `kent-tokyo/chemilva`, workflow `publish-chemilva-npm.yml`,
environment `npm`). npm accepts a trusted publisher only for a package that
already exists, so the first version is published by hand: run the workflow by
hand, download its `chemilva-npm` artifact, then

```bash
npm publish kent-tokyo-chemilva-X.Y.Z.tgz --access public
npm trust github @kent-tokyo/chemilva --file publish-chemilva-npm.yml --repo kent-tokyo/chemilva --env npm --allow-publish
```
