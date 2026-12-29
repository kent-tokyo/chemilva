#!/usr/bin/env python3
"""Extract the Hazardous Materials Table (49 CFR 172.101) from eCFR XML.

A US government work (17 U.S.C. 105). Usage:

    python3 scripts/generators/import_us_hmt.py DATE [--xml FILE]

DATE is the eCFR point-in-time date (YYYY-MM-DD).
"""
import argparse
import gzip
import hashlib
import json
import re
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

DATA = Path(__file__).resolve().parents[2] / "crates/chemilva-transport/data"
URL = "https://www.ecfr.gov/api/versioner/v1/full/{date}/title-49.xml?part={part}"


def fetch(url):
    request = urllib.request.Request(url, headers={"Accept-Encoding": "gzip", "User-Agent": "chemilva-data"})
    with urllib.request.urlopen(request, timeout=600) as response:
        body = response.read()
        return gzip.decompress(body) if response.headers.get("Content-Encoding") == "gzip" else body


def text(element):
    return " ".join("".join(element.itertext()).split())


def items(value):
    return [v.strip() for v in value.split(",") if v.strip()]


def cell(element):
    """Cell text without footnote markers, and whether it had one."""
    marked = element.find(".//sup") is not None
    for sup in element.findall(".//sup"):
        sup.text = ""
    return text(element), marked


def section(xml, number):
    return next(d for d in ET.fromstring(xml).iter("DIV8") if d.get("N") == number)


def precedence(xml):
    """The precedence of hazard table of 173.2a(b)."""
    table = section(xml, "173.2a").find(".//TABLE")
    rows = [[cell(c) for c in tr] for tr in table.findall(".//TR")]
    columns = [c[0] for c in rows[0][1:]]
    body = []
    for row in rows[1:]:
        if len(row) != len(columns) + 1:
            continue  # footnotes and notes
        values = []
        for value, marked in row[1:]:
            if value in ("()", "(3)"):
                value = ""
            elif marked or value == "34":
                value = "3*"  # class 3, or 6.1 for pesticides
            values.append(value)
        body.append({"hazard": row[0][0], "values": values})
    if len(columns) != 15 or len(body) != 19:
        raise ValueError(f"precedence table changed: {len(columns)} x {len(body)}")
    return {"columns": columns, "rows": body}


def segregation(xml):
    """The road segregation table of 177.848(d)."""
    table = section(xml, "177.848").find(".//TABLE")
    rows = [[text(c) for c in tr] for tr in table.findall(".//TR")]
    columns = rows[0][3:]
    body = [{"class": r[1], "name": r[0], "values": r[3:]} for r in rows[1:]]
    if len(columns) != 18 or len(body) != 18 or any(len(r["values"]) != 18 for r in body):
        raise ValueError("segregation table changed")
    for i, row in enumerate(body):
        for j in range(18):
            if row["values"][j] != body[j]["values"][i]:
                raise ValueError(f"segregation table is not symmetric at {i},{j}")
    return {"columns": columns, "rows": body}


def square(xml, number, size):
    """The first table of a section, as a symmetric size x size table."""
    table = section(xml, number).find(".//TABLE")
    rows = [[text(c) for c in tr] for tr in table.findall(".//TR")]
    body = [r for r in rows if len(r) == size + 1][-size:]
    if len(body) != size:
        raise ValueError(f"{number}: segregation table changed")
    values = [r[1:] for r in body]
    for i in range(size):
        for j in range(size):
            if values[i][j] != values[j][i]:
                raise ValueError(f"{number}: not symmetric at {i},{j}")
    return {"rows": [{"name": r[0], "values": r[1:]} for r in body]}


def header(title, url, date, xml):
    return {
        "title": title,
        "publisher": "Office of the Federal Register, eCFR",
        "url": url,
        "amended_as_of": date,
        "sha256": hashlib.sha256(xml).hexdigest(),
        "note": "US government work. Extracted and restructured; not the official legal edition.",
    }


def parse(xml):
    """Rows of the table, with continuation rows filled from the entry above."""
    root = ET.fromstring(xml)
    section = next(d for d in root.iter("DIV8") if d.get("N") == "172.101")
    table = max(section.findall(".//TABLE"), key=lambda t: len(t.findall(".//TR")))
    entries, last = [], None
    for tr in table.findall(".//TR"):
        cells = [text(c) for c in tr]
        if len(cells) != 14 or cells[2] in ("Hazard class or Division", "(3)"):
            continue
        symbols, name, hazard, number, pg, labels, special, exceptions, non_bulk, bulk, passenger, cargo, location, other = cells
        if name:
            last = None
            if not hazard:
                continue  # a "see ..." cross-reference
        elif last and (pg or labels):
            symbols, name, hazard, number = last["symbols"], last["name"], last["class"], last["number"]
        else:
            continue
        forbidden = hazard == "Forbidden"
        if not forbidden and not re.fullmatch(r"(UN|NA|ID)\d{4}", number):
            raise ValueError(f"unexpected identification number {number!r} for {name!r}")
        row = {
            "number": "" if forbidden else number,
            "name": name,
            "class": "" if forbidden else hazard,
            "forbidden": forbidden,
            "symbols": symbols,
            "packing_group": pg,
            "labels": items(labels),
            "special_provisions": items(special),
            "exceptions": exceptions,
            "non_bulk_packaging": non_bulk,
            "bulk_packaging": bulk,
            "passenger_quantity": passenger,
            "cargo_quantity": cargo,
            "stowage_location": location,
            "stowage_other": items(other),
        }
        entries.append(row)
        last = row
    if len(entries) < 3000:
        raise ValueError(f"only {len(entries)} rows; the table layout may have changed")
    return entries


def main():
    args = argparse.ArgumentParser()
    args.add_argument("date")
    args.add_argument("--xml-dir", type=Path, help="directory holding part172/173/175/176/177.xml")
    options = args.parse_args()
    urls = {p: URL.format(date=options.date, part=p) for p in (172, 173, 175, 176, 177)}
    xml = {
        p: (options.xml_dir / f"part{p}.xml").read_bytes() if options.xml_dir else fetch(u)
        for p, u in urls.items()
    }
    hmt = header("49 CFR 172.101 Hazardous Materials Table", urls[172], options.date, xml[172])
    body = ",\n".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) for r in parse(xml[172]))
    DATA.mkdir(parents=True, exist_ok=True)
    (DATA / "us-hmt.json").write_text(
        '{"source":' + json.dumps(hmt) + ',"entries":[\n' + body + "\n]}\n", encoding="utf-8"
    )
    tables = {
        "sources": [
            header("49 CFR 173.2a Precedence of hazards", urls[173], options.date, xml[173]),
            header("49 CFR 177.848 Segregation table", urls[177], options.date, xml[177]),
            header("49 CFR 176.83 General segregation table", urls[176], options.date, xml[176]),
            header("49 CFR 175.78 Segregation table", urls[175], options.date, xml[175]),
        ],
        "precedence": precedence(xml[173]),
        "segregation": segregation(xml[177]),
        "vessel_segregation": square(xml[176], "176.83", 17),
        "aircraft_segregation": square(xml[175], "175.78", 11),
    }
    (DATA / "us-tables.json").write_text(json.dumps(tables, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
