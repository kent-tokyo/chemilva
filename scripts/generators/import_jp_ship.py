#!/usr/bin/env python3
"""Extract 別表第一 of 船舶による危険物の運送基準等を定める告示 from the MLIT PDF.

Laws and notices are not protected by copyright (著作権法 13 条). Usage:

    python3 scripts/generators/import_jp_ship.py PDF

The PDF is https://www.mlit.go.jp/maritime/content/001892633.pdf or the copy
under www.mlit.go.jp/notice/. Needs pdfplumber.
"""
import argparse
import hashlib
import json
import re
from pathlib import Path

import pdfplumber

DATA = Path(__file__).resolve().parents[2] / "crates/chemilva-transport/data"
MARKER = re.compile(r"(?<=[ぁ-んァ-ヶ一-龠ー）)])[P*＊]+(?=$|\n|］|［|（)")
# Cells whose text in the PDF is wrong, checked against the neighbouring rows.
NUMBER_FIXES = {"５１３": "2417"}


def value(cell):
    text = (cell or "").strip()
    return "" if text == "-" else text


def one_line(cell, joiner=""):
    return joiner.join(part.strip() for part in value(cell).split("\n"))


def noted(cell):
    """A value, with any footnote reference (SPnnn) set off by a space."""
    return re.sub(r"(?<=.)\s*(?=SP[0-9])", " ", one_line(cell))


def codes(cell):
    return value(cell).split()


def entry(row):
    number = NUMBER_FIXES.get(row[0].strip(), row[0].strip())
    if not re.fullmatch(r"[0-9]{4}", number):
        raise ValueError(f"unreadable UN number: {row[:3]}")
    name = value(row[1])
    markers = sorted(set("".join(MARKER.findall(name)).replace("＊", "*")))
    group = {"Ⅰ": "I", "Ⅱ": "II", "Ⅲ": "III"}.get(value(row[8]), value(row[8]))
    return {
        "number": f"UN{number}",
        "name_ja": one_line(MARKER.sub("", name)),
        "name_en": one_line(row[2], " "),
        "markers": markers,
        "category": one_line(row[3]),
        "subcategory": one_line(row[4]),
        "class": noted(row[5]),
        "compatibility_group": value(row[6]),
        "subsidiary": codes(row[7]),
        "packing_group": group,
        "limited_quantity": noted(row[9]),
        "excepted_quantity": noted(row[10]),
        "packaging": codes(row[11]),
        "packaging_provisions": codes(row[12]),
        "large_packaging": codes(row[13]),
        "large_packaging_provisions": codes(row[14]),
        "ibc": codes(row[15]),
        "ibc_provisions": codes(row[16]),
        "portable_tank": codes(row[17]),
        "portable_tank_provisions": codes(row[18]),
        "flexible_bulk_container": codes(row[19]),
        "special_provisions": codes(row[20]),
        "stowage": codes(row[21]),
        "segregation": codes(row[22]),
        "remarks": codes(row[23]),
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("pdf", type=Path)
    args = parser.parse_args()
    rows = []
    with pdfplumber.open(args.pdf) as pdf:
        for page in pdf.pages:
            for table in page.extract_tables():
                head = (table[0][0] or "").replace("\n", "")
                if len(table[0]) == 24 and head.startswith("国連番"):
                    rows += table[3:]
            page.flush_cache()
    entries = [entry(row) for row in rows]
    if len(entries) < 2800:
        raise ValueError(f"only {len(entries)} rows: the layout has changed")
    source = {
        "title": "船舶による危険物の運送基準等を定める告示 別表第一",
        "publisher": "国土交通省",
        "url": "https://www.mlit.go.jp/maritime/content/001892633.pdf",
        "amended_as_of": "2025-01-01",
        "sha256": hashlib.sha256(args.pdf.read_bytes()).hexdigest(),
        "note": "令和7年1月1日改正（告示第1390号）版の表を機械抽出したもの。公式の原本ではない。",
    }
    lines = ",\n".join(json.dumps(e, ensure_ascii=False, separators=(",", ":")) for e in entries)
    (DATA / "jp-ship.json").write_text(
        f'{{"source":{json.dumps(source, ensure_ascii=False)},\n"entries":[\n{lines}\n]}}\n'
    )
    print(f"{len(entries)} rows")


if __name__ == "__main__":
    main()
