# Check dangerous goods for transport: Japan's Fire Service Act and US 49 CFR UN numbers

**English** | [日本語](dangerous-goods-transport_ja.md)

Check a truck load against Japan's Fire Service Act (消防法) rules, or look up UN numbers in the US Hazardous Materials Table, offline.

Save this as `load.json`:

```json
{"id": "truck-1", "items": [
  {"id": "toluene", "category": "petroleum1", "water_soluble": false, "quantity": "200", "unit": "l"}
]}
```

```bash
chemilva transport load.json                     # Japan, Fire Service Act road load
echo '{"op":"lookup","number":"1090"}' | chemilva transport - --rules us49   # US 49 CFR
```

For 200 L of petroleum class 1 (water-insoluble), the report gives a multiple of the designated quantity of 1, hazard grade II, the caution 火気厳禁 and whether the vehicle measures are required. The second command returns the UN1090 (acetone) entry: class 3, packing group II and quantity limits for passenger and cargo aircraft.

`--rules jp-air` and `--rules jp-ship` look up Japan's lists for air and sea carriage.

## Limits

Not a compliance decision. You supply the categories; missing facts give `missing` or `undetermined`, never "not regulated". IMDG and IATA are not covered. See [`chemilva-transport`](../../crates/chemilva-transport/README.md) for data editions and what is not checked.

[All guides](README.md)
