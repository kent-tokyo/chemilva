# chemilva (Python)

Chemilva checks safety data sheets (SDS), GHS classifications, chemical
regulation and mixtures offline in Python. Results carry their source, basis
date and what is still unconfirmed. It does not certify legal compliance.

```sh
pip install chemilva
```

```python
from chemilva import regulatory

assert regulatory.lookup(cas="71-43-2", as_of="2026-12-27").status == "needs_review"
```

It needs Python 3.9 or later. `import chemilva` gives `sds`, `ghs`, `classify`,
`transport`, `regulatory`, `hs` and `evaluate_mixture`.

## MCP server

<!-- mcp-name: io.github.kent-tokyo/chemilva -->

The package installs `chemilva-mcp`, a [Model Context Protocol](https://modelcontextprotocol.io)
server on stdin and stdout, so that an AI assistant can run the checks. With
[uv](https://docs.astral.sh/uv/):

```json
{"mcpServers": {"chemilva": {"command": "uvx", "args": ["--from", "chemilva", "chemilva-mcp"]}}}
```

Its five tools check a CAS number against a Japanese list, calculate a mixture's
GHS classification, check an SDS held as JSON, search HS codes and look up a UN
number. A Japanese sea or air lookup takes `as_of`, the date of carriage, and
answers from the edition that applies on it. They are read-only, use no network
and keep the sources, basis date and unconfirmed items in every answer.

## Guides

- [Look up Japanese chemical regulations by CAS number](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/japan-chemical-regulation-by-cas.md)
- [GHS classification of mixtures (CLP and JIS)](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/ghs-mixture-classification.md)
- [Validate a safety data sheet (SDS) as JSON](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/validate-sds-json.md)
- [Dangerous goods: Fire Service Act and US 49 CFR](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/dangerous-goods-transport.md)
- [HS code search for chemicals](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/hs-code-search.md)

[Full documentation](https://github.com/kent-tokyo/chemilva/blob/master/docs/chemilva/README.md) | [日本語ガイド](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/README_ja.md)

Also available: [Rust](https://crates.io/crates/chemilva), [command line](https://crates.io/crates/chemilva-cli), [Python](https://pypi.org/project/chemilva/) and [JavaScript](https://www.npmjs.com/package/@kent-tokyo/chemilva).

## `chemilva.mhlw`

Converts SDS documents to the MHLW standard JSON and validates it. It is the
former `sdsforge` Python package; `import sdsforge` becomes
`from chemilva import mhlw`. The wheels on PyPI include it. A source build
needs the feature:

```sh
maturin build --release -m crates/chemilva-py/Cargo.toml --features mhlw
```

```python
from chemilva import mhlw

findings = mhlw.validate(data)  # offline
data = mhlw.to_json("sds.pdf", backend="local", model="...", lang="ja")  # LLM
```

`to_json*` sends the document text to the backend you choose. `chemilva.mhlw.eval`
needs `pandas` and `tqdm`; `chemilva.mhlw.causasv_bridge` also needs `causasv`
and `scikit-learn`.
