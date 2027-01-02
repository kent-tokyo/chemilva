# @kent-tokyo/chemilva

Chemilva for JavaScript and WebAssembly: offline checks of Japanese chemical
regulation by CAS number, mixtures, GHS classifications, safety data sheets (SDS),
dangerous goods and HS codes. Results carry their
source, basis date and what is still unconfirmed. They do not certify legal
compliance.

```sh
npm install @kent-tokyo/chemilva
```

The WebAssembly is built from pure Rust: no C or C++ is compiled.

To build it from the repository instead (needs
[wasm-pack](https://github.com/wasm-bindgen/wasm-pack) except on x86_64 Linux):

```sh
rustup target add wasm32-unknown-unknown
scripts/release/build_npm.sh   # writes crates/chemilva-wasm/pkg
```

## Use

In a browser or a bundler:

```js
import init, { regulatory_screen_json } from "@kent-tokyo/chemilva";

await init();
const result = JSON.parse(
  regulatory_screen_json('{"cas":"108-10-1"}', "jp_ishl", "2027-04-01"),
);
console.log(result.status); // "needs_review": a list match is not a decision
```

In Node, pass the file instead of fetching it:

```js
import { readFileSync } from "node:fs";
import { initSync, sds_validate_json } from "@kent-tokyo/chemilva";

const wasm = new URL("chemilva_wasm_bg.wasm", import.meta.resolve("@kent-tokyo/chemilva"));
initSync({ module: readFileSync(wasm) });
```

Inputs and results are JSON strings with the same schema as the Rust, Python and
command line versions. Dates are `YYYY-MM-DD`. Errors are thrown as strings. Call
`free()` on a class instance when you are done with it.

| Function | What it does |
|---|---|
| `regulatory_lookup_json(query, jurisdiction, as_of)` | Japanese PRTR/SDS list |
| `regulatory_screen_json(query, law, as_of, snapshots?)` | one law, in the bundled Japanese lists or local snapshots |
| `regulatory_suggest_json(text, limit)` | `[{cas_numbers, names, laws}]` for listed names containing the text; width, case, kana and hyphens are ignored |
| `regulatory_laws_json()` | laws with a bundled list and the period each edition covers |
| `regulatory_code_lookup_json(namespace, value, law, as_of, snapshots)` | source identifiers other than CAS |
| `new RegulatoryRegistry(snapshots?)`: `screen`, `screen_code` | the same with a reusable index |
| `mixture_evaluate_json(mixture, as_of, rules?)` | concentration rules; default Japanese PRTR/SDS products |
| `prtr_handled_json(input)` | annual handled amount per listed substance under Japan's PRTR/SDS law, from issued quantities and formulations; see [the regulatory crate](https://github.com/kent-tokyo/chemilva/blob/master/crates/chemilva-regulatory/README.md#handled-amounts-prtr) |
| `composition_expand_json(input)` | a product made of materials and substances, as per-substance ranges; see [the schema](https://github.com/kent-tokyo/chemilva/blob/master/crates/chemilva-regulatory/README.md#hierarchical-formulations) |
| `ghs_lookup_json(query, jurisdiction, as_of, datasets)` | published classifications in your dataset; none is bundled |
| `sds_check_statements_json(mhlw, lang)`, `sds_with_published_statements_json(mhlw, lang)`, `ghs_detect_sds_language(text)`, `ghs_detect_language(text)`, `ghs_check_sds_headings(text, lang)`, `ghs_label_json(request)`, `ghs_check_label_json(request)` | compare or fill statement texts; tell an SDS's language |
| `ghs_statement(code, lang)`, `ghs_signal_word(word, lang)`, `ghs_sds_heading(number, lang)`, `ghs_statement_source(lang)`, `ghs_statement_languages(code)` | official wording in EU languages, `ja`, `ko` and `zh-tw`; `undefined` where the sources give none |
| `new GhsCatalog(datasets)`: `lookup` | the same with a reusable index |
| `classify_mixture_json(mixture, "clp" \| "jis")` | rule-based GHS classification of a mixture; missing data give `undetermined` |
| `classify_mixture_explained_json(mixture, "clp" \| "jis")` | the same, with what would settle results held by concentration ranges (`resolution`) |
| `sds_check_us49_json(document)` | compare SDS section 14 with the US Hazardous Materials Table |
| `us49_transport_json(request)` | UN number lookup, packing groups, precedence and highway, vessel or aircraft segregation under US 49 CFR |
| `jp_air_transport_json(request)` | UN number and name lookup in Japan's air list, with passenger and cargo aircraft limits |
| `jp_ship_transport_json(request)` | UN number and name lookup in Japan's sea list of dangerous goods |
| `check_jp_road_transport_json(load)` | Fire Service Act road carriage checks (Japan); not a compliance decision |
| `sds_validate_json`, `sds_validate_detailed_json` | consistency checks, overall and by area |
| `sds_roundtrip_json(document)` | read and write back without adding anything |
| `sds_compare_json(old, new)` | differences between revisions |
| `sds_screen_json(document, as_of)` | identity checks and Japanese lists for every component |
| `sds_assess_changes_json(documents, previous, current)` | effect of a revised list |
| `sds_from_mhlw_json(mhlw, source?)`, `sds_to_mhlw_json(document)` | MHLW SDS data exchange format |
| `regulatory_label(code, lang)`, `ghs_endpoint_label(key, lang)` | display names in `ja`, `en`, `zh-cn`, `zh-tw`, `ko` |
| `new HsTable("import" \| "export")`: `lookup`, `search`, `suggest` | Japanese codes in chapters 28, 29 and 38; suggestions are not a ruling |

SDS document conversion with an LLM (`chemilva-mhlw`) and name resolution
(`chemilva-resolver`) are not included.

The WebAssembly file is about 17 MB, or 2.2 MB with gzip, because the lists are
bundled. Serve it compressed.

## Guides

- [Look up Japanese chemical regulations by CAS number](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/japan-chemical-regulation-by-cas.md)
- [GHS classification of mixtures (CLP and JIS)](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/ghs-mixture-classification.md)
- [Validate a safety data sheet (SDS) as JSON](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/validate-sds-json.md)
- [Dangerous goods: Fire Service Act and US 49 CFR](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/dangerous-goods-transport.md)
- [HS code search for chemicals](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/hs-code-search.md)

[Full documentation](https://github.com/kent-tokyo/chemilva/blob/master/docs/chemilva/README.md) | [日本語ガイド](https://github.com/kent-tokyo/chemilva/blob/master/docs/guides/README_ja.md)

Also available: [Rust](https://crates.io/crates/chemilva), [command line](https://crates.io/crates/chemilva-cli), [Python](https://pypi.org/project/chemilva/) and [JavaScript](https://www.npmjs.com/package/@kent-tokyo/chemilva).

## Moving from chematic-wasm

The functions that `chematic-wasm` offered through its `regulatory`, `ghs` and
`sds` features have the same names and arguments here. Change the import. Reports
can have more fields than those of Chemilva 0.1.0; see the
[changelog](https://github.com/kent-tokyo/chemilva/blob/master/CHANGELOG.md).

## License

MIT OR Apache-2.0. The bundled public data has its own terms: see
`THIRD_PARTY_NOTICES.md`.
