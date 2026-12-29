#!/usr/bin/env python3
"""Apply the amendment of 2026-11-30 (in force 2027-01-01) to 別表第一.

Writes `jp-ship-2027.json`: every row of each UN number the amendment touches,
as it reads from 2027-01-01. The changes are transcribed by hand from the
official gazette (官報 令和8年11月30日 号外第259号, pages 31 and 32) and are
applied to the extracted 2025 table. Each replaced text must be present, so a
transcription that does not match the table stops the run. Usage:

    python3 scripts/generators/apply_jp_ship_2027.py PAGE31.pdf PAGE32.pdf
"""
import argparse
import copy
import hashlib
import json
from pathlib import Path

DATA = Path(__file__).resolve().parents[2] / "crates/chemilva-transport/data"
URL = "https://www.kanpo.go.jp/20261130/20261130g00259/20261130g002590031f.html"


class Table:
    def __init__(self, entries):
        self.rows = {}
        for e in entries:
            self.rows.setdefault(e["number"][2:], []).append(copy.deepcopy(e))
        self.touched = set()

    def select(self, number, groups=None):
        rows = [r for r in self.rows[number] if groups is None or r["packing_group"] in groups]
        if not rows:
            raise ValueError(f"UN{number}: no row for packing group {groups}")
        self.touched.add(number)
        return rows

    def swap(self, number, field, old, new, groups=None):
        """Replace the values `old` (in order, adjacent) of a list field by `new`."""
        for row in self.select(number, groups):
            values = row[field]
            at = next((i for i in range(len(values)) if values[i : i + len(old)] == old), None)
            if at is None:
                raise ValueError(f"UN{number} {field}: {old} is not in {values}")
            values[at : at + len(old)] = new
            # Keep the first of a repeated code (3538 備考 prints SP396 twice).
            row[field] = list(dict.fromkeys(values))

    def fill(self, number, field, new, groups=None):
        """Fill a list field printed as `-`."""
        for row in self.select(number, groups):
            if row[field]:
                raise ValueError(f"UN{number} {field}: expected `-`, found {row[field]}")
            row[field] = list(new)

    def text(self, number, field, old, new, groups=None):
        """Replace text inside a text field."""
        for row in self.select(number, groups):
            if row[field].count(old) != 1:
                raise ValueError(f"UN{number} {field}: {old!r} is not once in {row[field]!r}")
            row[field] = row[field].replace(old, new)

    def delete(self, number):
        self.select(number)
        self.rows[number] = []

    def add(self, entry):
        number = entry["number"][2:]
        rows = self.rows.setdefault(number, [])
        if any(r["packing_group"] == entry["packing_group"] for r in rows):
            raise ValueError(f"UN{number} {entry['packing_group']}: already listed")
        rows.append(entry)
        rows.sort(key=lambda r: len(r["packing_group"]))
        self.touched.add(number)


def row(number, name_ja, name_en, category, class_, **fields):
    lists = (
        "markers subsidiary packaging packaging_provisions large_packaging "
        "large_packaging_provisions ibc ibc_provisions portable_tank portable_tank_provisions "
        "flexible_bulk_container special_provisions stowage segregation remarks"
    ).split()
    entry = {
        "number": f"UN{number}",
        "name_ja": name_ja,
        "name_en": name_en,
        "markers": [],
        "category": category,
        "subcategory": "",
        "class": class_,
        "compatibility_group": "",
        "subsidiary": [],
        "packing_group": "",
        "limited_quantity": "",
        "excepted_quantity": "",
    }
    entry.update({k: [] for k in lists if k not in entry})
    unknown = set(fields) - set(entry)
    if unknown:
        raise ValueError(f"unknown fields: {unknown}")
    entry.update(fields)
    return entry


def amend(t):
    for n in ("0012", "0014"):
        t.fill(n, "packaging_provisions", ["PP100"])
    t.swap("1040", "subsidiary", ["2.1"], ["2.1", "8"])
    t.fill("1041", "subsidiary", ["8"])
    t.swap("1075", "remarks", ["SP392"], ["SP392", "SP412"])
    t.swap("1599", "portable_tank_provisions", ["TP1"], ["TP2"], ["III"])
    t.fill("1727", "subsidiary", ["6.1"])
    t.swap("1761", "portable_tank_provisions", ["TP1"], ["TP2"], ["III"])
    t.text("1790", "name_ja", "［フッ酸］", "")
    t.swap("1897", "portable_tank_provisions", ["TP1"], ["TP2"])
    t.swap("1965", "remarks", ["SP392"], ["SP392", "SP412"])

    t.text("2020", "name_ja", "固体）", "固体）（毒性のもの）")
    t.text("2020", "name_ja", "ペンタクロロフェノール", "ペンタクロロフェノール及び他に品名が明示されているもの")
    t.text("2020", "name_ja", "ジクロロフェノール、テトラクロロフェノール等", "テトラクロロフェノール")
    t.text("2020", "name_en", "CHLOROPHENOLS, SOLID", "CHLOROPHENOLS, TOXIC, SOLID, N.O.S.")
    t.swap("2020", "remarks", ["SP205"], ["SP205", "SP274"])
    t.text("2021", "name_ja", "液体）", "液体）（毒性のもの）（他に品名が明示されているものを除く。）")
    t.text("2021", "name_ja", "［ジクロロフェノール等］", "")
    t.text("2021", "name_en", "CHLOROPHENOLS, LIQUID", "CHLOROPHENOLS, TOXIC, LIQUID, N.O.S.")
    t.fill("2021", "remarks", ["SP274"])

    t.fill("2029", "packaging_provisions", ["PP98"])
    t.swap("2029", "stowage", ["D"], ["D", "SW1"])
    t.swap("2029", "stowage", ["SW2"], ["SW2", "SW11", "H2", "H3"])
    for n in ("2046", "2052"):
        t.swap(n, "portable_tank_provisions", ["TP1"], ["TP2"])
    t.swap("2203", "stowage", ["E"], ["D"])
    t.swap("2225", "segregation", ["SGG1"], ["SG36", "SG49", "SGG1"])
    for n in ("2235", "2279", "2315", "2321"):
        t.swap(n, "portable_tank_provisions", ["TP1"], ["TP2"])
    t.add(
        row(
            "2348", "アクリル酸ブチル（安定剤入りのもの）", "BUTYL ACRYLATES, STABILIZED",
            "引火性液体類", "3", markers=["*"], packing_group="II", limited_quantity="1L",
            excepted_quantity="E2", packaging=["P001"], ibc=["IBC02"], portable_tank=["T4"],
            portable_tank_provisions=["TP1"], stowage=["C", "SW1", "SW2"], remarks=["SP386"],
        )
    )
    t.swap("2372", "portable_tank", ["T4"], ["T7"])
    t.swap("2372", "portable_tank_provisions", ["TP1"], ["TP1", "TP28"])
    t.fill("2372", "subsidiary", ["6.1", "8"])
    for n in ("2433", "2504", "2514", "2515", "2518"):
        t.swap(n, "portable_tank_provisions", ["TP1"], ["TP2"])
    t.swap("2735", "portable_tank_provisions", ["TP1"], ["TP2"], ["II"])
    t.text("2810", "name_ja", "限る。）", "限る。）［2,4-ジフルオロアニリン］", ["I"])
    t.text("2810", "name_ja", "有しないもの）", "有しないもの）［2,4-ジフルオロアニリン］", ["II", "III"])
    for n in ("2857", "3358"):
        t.text(n, "name_ja", "冷凍機器類", "冷凍機類又は加熱機類")
    t.text("2857", "name_ja", "冷凍機又は冷蔵庫", "ヒートポンプ")
    t.text("2857", "name_en", "MACHINES", "MACHINES or HEATING MACHINES")
    t.text("3358", "name_ja", "限る。）", "限る。）［ヒートポンプ］")
    t.text("3358", "name_en", "MACHINES", "MACHINES or HEATING MACHINES")

    t.text("2862", "name_ja", "除く。）", "除く。）（呼吸域粒子を10％未満含むものに限る。）", ["III"])
    t.text("2862", "name_en", "form", "form, containing less than 10% respirable particles", ["III"])
    t.add(
        row(
            "2862",
            "五酸化バナジウム粉末（溶融固化したものを除く。）（呼吸域粒子を10％以上含むものに限る。）",
            "VANADIUM PENTOXIDE, non-fused form, containing not less than 10% respirable particles",
            "毒物類", "6.1", subcategory="毒物", packing_group="II", limited_quantity="500g",
            excepted_quantity="E4", packaging=["P002"], ibc=["IBC08"], ibc_provisions=["B2", "B4"],
            portable_tank=["T1"], portable_tank_provisions=["TP33"], stowage=["A"],
        )
    )
    t.delete("2941")
    t.text("3028", "packing_group", "III", "")
    t.swap("3082", "packaging_provisions", ["PP1"], ["PP1", "PP99"])
    t.swap("3082", "remarks", ["SP375"], ["SP375", "SP413"])
    t.swap("3166", "remarks", ["SP961"], ["SP961", "SP980"])
    t.swap("3171", "remarks", ["SP971"], ["SP971", "SP980"])
    t.swap("3300", "subsidiary", ["2.1"], ["2.1", "8"])
    t.swap("3408", "portable_tank_provisions", ["TP1"], ["TP2"])
    t.swap("3480", "remarks", ["SP387"], ["SP387", "SP410"])
    t.swap("3481", "remarks", ["SP390"], ["SP390", "SP410"])
    t.text("3536", "name_ja", "内蔵されるリチウム電池", "設置されたリチウムイオン電池")
    t.text("3536", "name_ja", "（リチウムイオン電池又はリチウム金属電池に限る）", "")
    t.text("3536", "name_en", " lithium ion batteries or lithium metal batteries", "")
    t.text("3536", "name_en", "LITHIUM BATTERIES", "LITHIUM ION BATTERIES")
    t.swap("3536", "remarks", ["SP389"], ["SP389", "SP410"])
    t.text("3538", "name_ja", "除く。）", "除く。）［磁気共鳴画像診断装置］")
    t.swap("3538", "remarks", ["SP391"], ["SP391", "SP396", "SP411"])
    for n in ("3551", "3552"):
        t.swap(n, "remarks", ["SP401"], ["SP401", "SP410"])
    for n in ("3556", "3557"):
        t.swap(n, "remarks", ["SP405"], [])
        t.swap(n, "remarks", ["SP961"], ["SP961", "SP980"])
    t.swap("3558", "remarks", ["SP404", "SP405"], [])
    t.swap("3558", "remarks", ["SP977"], ["SP977", "SP980"])

    chlorophenols = "クロロフェノール類（固体）"
    listed = "（他に品名が明示されているものを除く。）"
    common = dict(
        packing_group="II", limited_quantity="1kg", excepted_quantity="E2", packaging=["P002"],
        ibc=["IBC08"], ibc_provisions=["B2", "B4"], portable_tank=["T3"],
        portable_tank_provisions=["TP33"],
    )
    t.add(
        row(
            "3561", f"{chlorophenols}（腐食性かつ毒性のもの）{listed}",
            "CHLOROPHENOLS, CORROSIVE, TOXIC, SOLID, N.O.S.", "腐食性物質", "8",
            subsidiary=["6.1"], stowage=["B", "SW2"], remarks=["SP274"], **common,
        )
    )
    t.add(
        row(
            "3562", f"{chlorophenols}（腐食性のもの）{listed}",
            "CHLOROPHENOLS, CORROSIVE, SOLID, N.O.S.", "腐食性物質", "8", stowage=["A"], **common,
        )
    )
    for number, ja, en in (
        ("3563", "リチウム金属電池", "LITHIUM METAL BATTERIES"),
        ("3564", "ナトリウムイオン電池", "SODIUM ION BATTERIES"),
    ):
        t.add(
            row(
                number, f"貨物輸送ユニットに設置された{ja}", f"{en} INSTALLED IN CARGO TRANSPORT UNIT",
                "有害性物質", "9", special_provisions=["SP389"], stowage=["D", "SW1", "SW2"],
                remarks=["SP389", "SP410"],
            )
        )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("pages", type=Path, nargs=2, help="gazette pages 31 and 32")
    args = parser.parse_args()
    base = json.loads((DATA / "jp-ship.json").read_text(encoding="utf-8"))
    table = Table(base["entries"])
    amend(table)
    digest = hashlib.sha256(b"".join(p.read_bytes() for p in args.pages)).hexdigest()
    source = {
        "title": "船舶による危険物の運送基準等を定める告示 別表第一",
        "publisher": "国土交通省",
        "url": URL,
        "amended_as_of": "2027-01-01",
        "sha256": digest,
        "note": "令和8年11月30日公布の改正（官報 号外第259号31〜32頁、令和9年1月1日施行）を令和7年版の表に適用したもの。改正箇所は手作業で転記。sha256は両頁のPDFを連結した値。公式の原本ではない。",
    }
    numbers = sorted(f"UN{n}" for n in table.touched)
    entries = [e for n in sorted(table.touched) for e in table.rows[n]]
    body = ",\n".join(json.dumps(e, ensure_ascii=False, separators=(",", ":")) for e in entries)
    (DATA / "jp-ship-2027.json").write_text(
        f'{{"source":{json.dumps(source, ensure_ascii=False)},\n'
        f'"replaced":{json.dumps(numbers)},\n"entries":[\n{body}\n]}}\n',
        encoding="utf-8",
    )
    print(f"{len(numbers)} numbers, {len(entries)} rows")


if __name__ == "__main__":
    main()
