# chemilva-transport

Offline checks for carrying dangerous goods: road carriage (運搬) in Japan under
the Fire Service Act (消防法), Japan's lists of dangerous goods for carriage by
sea and air, and the US rules of 49 CFR for highway, vessel and aircraft carriage.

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
For Japan, sea and air transport, tank trucks, storage, container specifications and local
ordinances are not covered; each report lists what was not checked.

The rules follow the text on e-Gov retrieved on 2026-12-29 (the revision ids are
in every report). The text of the regulations is not reproduced.

## US rules (49 CFR)

`us49` looks up UN numbers and names in the Hazardous Materials Table (172.101),
assigns packing groups from test values (173.121, .133, .137), ranks two hazards
(173.2a) and checks which packages may share a highway vehicle (177.848), or need
separation on a vessel (176.83(b)) or an aircraft (175.78), chosen with
`"mode": "vessel"` or `"aircraft"`. Passenger and cargo aircraft quantity limits
and the vessel stowage category are fields of each table row.

```rust
let out = chemilva_transport::us49::answer_json(r#"{"op":"lookup","number":"1090"}"#)?;
assert!(out.contains("Acetone"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

These are US rules. They do not replace the IMDG Code, the IATA regulations,
ADR or Japanese law. Special provisions, approvals and exceptions are not
applied. A number that is not in the table is not "unregulated".

The tables are extracted from eCFR as amended to 2026-12-23
(`scripts/generators/import_us_hmt.py`); every answer names the source and the
SHA-256 of its XML. They are a US government work, restructured here, and not
the official legal edition.

## Japan, sea

`jp_ship` looks up UN numbers and Japanese or English names in 別表第一 of
船舶による危険物の運送基準等を定める告示: class, packing group, limited and
excepted quantities, packaging, stowage, segregation codes and special
provisions, as published.

```rust
let out = chemilva_transport::jp_ship::answer_json(r#"{"op":"lookup","number":"1090"}"#)?;
assert!(out.contains("アセトン"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The data are machine-extracted from the version amended on 2025-01-01. **The
amendment in force from 2027-01-01 is not reflected.** Segregation codes and
special provisions are not applied, and the markers `P` and `*` are returned as
they are.

## Japan, air

`jp_air` looks up 別表第一 of 航空機による爆発物等の輸送基準等を定める告示: class,
labels, and for each packing group the packing instruction and quantity limit
for limited quantity, passenger aircraft and cargo aircraft. `積載禁止` means
forbidden.

```rust
let out = chemilva_transport::jp_air::answer_json(r#"{"op":"lookup","number":"1090"}"#)?;
assert!(out.contains("364"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The data are machine-extracted from the version **applying from 2027-01-01**.
Special provisions, the other tables and the remarks are not applied.

## Rust: road loads in Japan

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
