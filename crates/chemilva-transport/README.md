# chemilva-transport

Offline checks for carrying dangerous goods. The first rule set is road
carriage (運搬) in Japan under the Fire Service Act (消防法).

Given the goods on one vehicle, it reports:

- the multiple of the designated quantity (指定数量) per item and in total, and
  whether the measures that start at one apply (the 「危」 sign, a fire
  extinguisher, care when stopping);
- the hazard grade (危険等級), the cautions to show on each container and the
  coverings needed;
- which goods may not share the vehicle (規則 別表第4), with the exemption for
  one tenth of the designated quantity or less;
- for an uncategorised flammable liquid with test values, the candidate class 4
  categories.

It is **not** a compliance decision. Categories are taken as you supply them.
Facts that are missing give `missing` or `undetermined`, never "not regulated".
Sea and air transport, tank trucks, storage, container specifications and local
ordinances are not covered; each report lists what was not checked.

The rules follow the text on e-Gov retrieved on 2026-12-29 (the revision ids are
in every report). The text of the regulations is not reproduced.

## Rust

```rust
use chemilva_transport::jp_road::{Applies, check_json};
let report = check_json(r#"{"id":"truck-1","items":[
  {"id":"toluene","category":"petroleum1","water_soluble":false,"quantity":"200","unit":"l"}]}"#)?;
let report: serde_json::Value = serde_json::from_str(&report)?;
assert_eq!(report["designated_quantity_measures"], "required");
# let _ = Applies::Required;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Quantities are decimal strings in kg or l, as the category requires.

## Licence

MIT or Apache-2.0.
