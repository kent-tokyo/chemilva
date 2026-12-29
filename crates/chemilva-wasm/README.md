# @kent-tokyo/chemilva

Chemilva for JavaScript: offline checks of Japanese chemical regulation,
mixtures, GHS classifications, SDS documents and HS codes. Results carry their
source, basis date and what is still unconfirmed. They do not certify legal
compliance.

```sh
npm install @kent-tokyo/chemilva
```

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
| `composition_expand_json(input)` | a product made of materials and substances, as per-substance ranges; see [the schema](https://github.com/kent-tokyo/chemilva/blob/master/crates/chemilva-regulatory/README.md#hierarchical-formulations) |
| `ghs_lookup_json(query, jurisdiction, as_of, datasets)` | published classifications in your dataset; none is bundled |
| `sds_check_statements_json(mhlw, lang)`, `sds_with_published_statements_json(mhlw, lang)`, `ghs_detect_sds_language(text)` | compare or fill statement texts; tell an SDS's language |
| `ghs_statement(code, lang)`, `ghs_signal_word(word, lang)`, `ghs_sds_heading(number, lang)` | official wording in EU languages, `ja`, `ko` and `zh-tw`; `undefined` where the sources give none |
| `new GhsCatalog(datasets)`: `lookup` | the same with a reusable index |
| `classify_mixture_json(mixture, "clp" \| "jis")` | rule-based GHS classification of a mixture; missing data give `undetermined` |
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

## Moving from chematic-wasm

The functions that `chematic-wasm` offered through its `regulatory`, `ghs` and
`sds` features have the same names and arguments here. Change the import. Reports
can have more fields than those of Chemilva 0.1.0; see the
[changelog](https://github.com/kent-tokyo/chemilva/blob/master/CHANGELOG.md).

## License

MIT OR Apache-2.0. The bundled public data has its own terms: see
`THIRD_PARTY_NOTICES.md`.
