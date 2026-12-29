#!/usr/bin/env python3
"""Extract 別表第一 of 航空機による爆発物等の輸送基準等を定める告示 from the JCAB PDF.

Laws and notices are not protected by copyright (著作権法 13 条). Usage:

    python3 scripts/generators/import_jp_air.py PDF

The PDF is the 別表第１ file for the version applying from 2027-01-01, published
at https://safetyp.cab.mlit.go.jp/. Needs pdfplumber.
"""
import argparse
import hashlib
import json
import re
from pathlib import Path

import pdfplumber

DATA = Path(__file__).resolve().parents[2] / "crates/chemilva-transport/data"
URL = (
    "https://safetyp.cab.mlit.go.jp/wp-content/uploads/2026/12/02-%EF%BC%88%E7%88%86%E7%99%BA"
    "%E7%89%A9%E7%AD%89%E5%91%8A%E7%A4%BA%EF%BC%89%E5%88%A5%E8%A1%A8%E7%AC%AC%EF%BC%91%EF"
    "%BC%88270101%EF%BC%89.pdf"
)
GROUPS = {"1": "I", "2": "II", "3": "III", "I": "I", "II": "II", "III": "III", "Ⅰ": "I", "Ⅱ": "II", "Ⅲ": "III", "-": ""}


# Rows whose packing group cell is incomplete in the PDF. 2546 prints only `1`
# beside three lines of values, the same ones as zirconium powder (2008).
GROUP_FIXES = {"2546": "1\n2\n3"}


def lines(cell):
    return [part.strip() for part in (cell or "").split("\n") if part.strip()] or ["-"]


def joined(parts, joiner=""):
    """Wrapped lines of one value; `-` is empty."""
    return joiner.join(p for p in parts if p != "-")


def codes(cell):
    return [v for part in lines(cell) for v in part.split() if v != "-"]


def by_position(page, row, column, group_column=7):
    """One value for each packing group, for a cell that leaves some out: match
    each line to the packing group printed at the same height."""
    def placed(index):
        box = row.cells[index]
        return [(t["text"].strip(), t["top"] - box[1]) for t in page.crop(box).extract_text_lines()]

    groups = placed(group_column)
    values = ["-"] * len(groups)
    for text, top in placed(column):
        nearest = min(range(len(groups)), key=lambda i: abs(groups[i][1] - top))
        if abs(groups[nearest][1] - top) > 3:
            raise ValueError(f"cannot align {text!r} with a packing group")
        values[nearest] = text
    return [joined([v]) for v in values]


def per_group(cell, count, locate):
    """One value for each packing group of the row."""
    parts = lines(cell)
    if count == 1:
        return [joined(parts)]
    if len(parts) == count:
        return [joined([p]) for p in parts]
    if len(parts) == 1:
        return [joined(parts)] * count
    return locate()


def entry(page, position, row):
    number = (row[2] or "").strip()
    if not re.fullmatch(r"[0-9]{4}|-", number):
        raise ValueError(f"unreadable UN number: {row[:3]}")
    english = " ".join(lines(row[1]))
    groups = lines(GROUP_FIXES.get(number, row[7]))
    if len(groups) == 1 and len(lines(row[8])) > 1:
        raise ValueError(f"more values than packing groups: {row[:3]}")
    columns = [
        per_group(row[i], len(groups), lambda i=i: by_position(page, position, i))
        for i in range(8, 15)
    ]
    options = []
    for i, group in enumerate(groups):
        excepted, lp, lq, pp, pq, cp, cq = (column[i] for column in columns)
        options.append(
            {
                "packing_group": GROUPS[group],
                "excepted_quantity": excepted,
                "limited": {"instruction": lp, "quantity": lq},
                "passenger": {"instruction": pp, "quantity": pq},
                "cargo": {"instruction": cp, "quantity": cq},
            }
        )
    return {
        "number": "" if number == "-" else f"UN{number}",
        "name_ja": joined(lines(row[0])),
        "name_en": english.replace("*", "").strip(),
        "markers": ["*"] if "*" in english else [],
        "class": joined(lines(row[3]), " "),
        "compatibility_group": joined(lines(row[4]), " "),
        "subsidiary": codes(row[5]),
        "labels": codes(row[6]),
        "options": options,
        "special_provisions": codes(row[15]),
    }


def is_header(row):
    return row[0] in ("品 名", "日本語名", None) and row[1] in (None, "英語名")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("pdf", type=Path)
    args = parser.parse_args()
    entries = []
    with pdfplumber.open(args.pdf) as pdf:
        for page in pdf.pages:
            for table in page.find_tables():
                rows = table.extract()
                if len(rows[0]) != 16:
                    raise ValueError("the table layout has changed")
                entries += [
                    entry(page, position, row)
                    for position, row in zip(table.rows, rows)
                    if not is_header(row)
                ]
            page.flush_cache()
    if len(entries) < 2600:
        raise ValueError(f"only {len(entries)} rows: the layout has changed")
    source = {
        "title": "航空機による爆発物等の輸送基準等を定める告示 別表第一",
        "publisher": "国土交通省航空局",
        "url": URL,
        "amended_as_of": "2027-01-01",
        "sha256": hashlib.sha256(args.pdf.read_bytes()).hexdigest(),
        "note": "令和9年1月1日適用版の表を機械抽出したもの。公式の原本ではない。",
    }
    body = ",\n".join(json.dumps(e, ensure_ascii=False, separators=(",", ":")) for e in entries)
    (DATA / "jp-air.json").write_text(
        f'{{"source":{json.dumps(source, ensure_ascii=False)},\n"entries":[\n{body}\n]}}\n'
    )
    print(f"{len(entries)} rows")


if __name__ == "__main__":
    main()
