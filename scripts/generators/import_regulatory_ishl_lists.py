#!/usr/bin/env python3
"""Import three MHLW ISHL substance lists beside the label/SDS notification list.

`exposure`: concentration standard values (安衛則第577条の2第2項).
`carcinogen`: substances whose work records are kept for 30 years.
`skin`: skin-hazardous chemicals requiring impervious protective equipment.
No network requests. CAS numbers are references; legal scope is the name.
"""
import argparse
import datetime as dt
from pathlib import Path
import re
import sys
import unicodedata

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from scripts.generators.regulatory_source_common import cas_values, period, scope, snapshot, source, stamp_snapshot, tomorrow, write_snapshot

PAGE = "https://www.mhlw.go.jp/stf/seisakunitsuite/bunya/0000099121_00005.html"
TERMS = "https://www.mhlw.go.jp/chosakuken/index.html"
LISTS = {
    "exposure": dict(law="jp_ishl_exposure_limit", url="https://www.mhlw.go.jp/content/11300000/001778545.xlsx",
                     sheet="濃度基準値等一覧", title="濃度基準値設定物質一覧（2026-12-10更新、2027年10月適用分まで）",
                     start="2026-10-01", last="2027-10-01", header_row=3, header={1: "物質名", 2: "CAS RN"}),
    "carcinogen": dict(law="jp_ishl_carcinogen", url="https://www.mhlw.go.jp/content/11300000/001708897.xlsx",
                       sheet="R10.4.1適用分", title="がん原性物質（作業記録等30年保存）一覧（2026-06-05更新、2028年4月適用分まで）",
                       start="2026-04-01", last="2028-04-01", header_row=8, header={1: "CAS RN", 6: "適用時期"}),
    "skin": dict(law="jp_ishl_skin", url="https://www.mhlw.go.jp/content/11300000/001708898.xlsx",
                 sheet="R9.4.1施行版 (公表用) ", title="皮膚等障害化学物質一覧（2026-04-01更新、2027年4月適用分まで）",
                 start="2026-04-01", last="2027-04-01", header_row=8, header={1: "CAS RN", 9: "適用日"}),
}
EPOCH = dt.date(1899, 12, 30)


def clean(v) -> str:
    return "" if v is None else str(v).strip()


def day(v) -> str:
    """A date cell: Excel serial, datetime, or the amendment note of the limit list."""
    if isinstance(v, dt.datetime):
        return v.date().isoformat()
    if isinstance(v, int):
        return (EPOCH + dt.timedelta(days=v)).isoformat()
    m = re.fullmatch(r"(?:下線部について令和|R)([0-9]+)[年.]([0-9]+)[月.]([0-9]+)日?", clean(v))
    if m:
        year, month, date = map(int, m.groups())
        return dt.date(2018 + year, month, date).isoformat()
    raise ValueError(f"unexpected date cell: {v!r}")


def table(path, spec):
    import openpyxl
    book = openpyxl.load_workbook(path, data_only=True)
    if book.sheetnames != [spec["sheet"]]:
        raise ValueError("MHLW workbook sheet layout changed; review importer")
    sheet = book.worksheets[0]
    for column, text in spec["header"].items():
        if clean(sheet.cell(spec["header_row"], column).value) != text:
            raise ValueError("MHLW workbook columns changed; review importer")
    merged = {}
    for area in sheet.merged_cells.ranges:
        anchor = sheet.cell(area.min_row, area.min_col).value
        for row in range(area.min_row, area.max_row + 1):
            for column in range(area.min_col, area.max_col + 1):
                merged[row, column] = anchor
    for row in range(spec["header_row"] + 1, sheet.max_row + 1):
        yield row, [merged.get((row, c), sheet.cell(row, c).value) for c in range(1, 10)]


def entry(spec, kind, row, legal_name, names, raw_cas, designation, codes, notes, start, suffix=""):
    names = list(dict.fromkeys(n for n in [legal_name, *names] if n and n != "－"))
    return dict(id=f"ISHL-{kind}:{names[0]}:{raw_cas}{suffix}", names=names,
                cas_numbers=cas_values(raw_cas), legal_name=names[0], designation=designation,
                codes={**codes, "source_row": str(row), "representative_cas_raw": raw_cas},
                notes=notes, scope=scope(names[0], notes), effective=period(start), announced_on=None,
                source_locator=f"{spec['sheet']}!row{row}")


def exposure(spec, rows):
    rows = list(rows)
    footnotes = {}
    for _, v in rows:
        m = re.search(r"(※[1-8１-８])の付されて|(※[1-8１-８])が付されて", clean(v[0]))
        if m:
            footnotes[m.group(1) or m.group(2)] = re.sub(r"^[0-9０-９]+\s+", "", clean(v[0]))
    for row, v in rows:
        if clean(v[0]) == "備考":
            return
        if not clean(v[0]):
            continue
        name = clean(v[0])
        twa, stel = clean(v[2]), clean(v[3])
        marks = "".join([name, twa, stel, clean(v[4]), clean(v[5])])
        notes = "\n".join(text for mark, text in footnotes.items() if mark in marks)
        yield entry(spec, "OEL", row, re.sub(r"※[0-9０-９]+", "", name), [], clean(v[1]),
                    "concentration_standard",
                    {"twa_limit_raw": twa, "stel_limit_raw": stel,
                     "sampling_method_raw": clean(v[4]), "analysis_method_raw": clean(v[5])},
                    notes, day(v[7]))


def carcinogen(spec, rows):
    for row, v in rows:
        if not clean(v[0]) and not clean(v[2]):
            continue
        m = re.fullmatch(r"令和([0-9]+)年度", unicodedata.normalize("NFKC", clean(v[5])))
        if not m:
            raise ValueError(f"unexpected fiscal year at row {row}")
        notes = "\n".join(filter(None, [
            clean(v[4]),
            "対象物質を労働安全衛生規則別表第2に規定する通知の裾切値以上含むものが対象。",
            "事業者が当該物質を臨時に取り扱う場合は30年間保存の対象から除外。"]))
        yield entry(spec, "CARC", row, clean(v[2]), [clean(v[1])], clean(v[0]) or "－",
                    "thirty_year_work_records", {"carcinogenicity_category_raw": clean(v[3])},
                    notes, f"{2018 + int(m.group(1))}-04-01")


def skin(spec, rows):
    for row, v in rows:
        if not clean(v[0]) or clean(v[0]).startswith(("※", "注")):
            continue
        ghs_name, law_name, note = clean(v[1]), clean(v[2]), clean(v[3])
        irritant, absorbed, special = (clean(v[i]) for i in (4, 5, 6))
        if not {irritant, absorbed, special} <= {"", "●", "●eye"} or not (irritant or absorbed or special):
            raise ValueError(f"unexpected hazard marks at row {row}")
        codes = {"cutoff_percent_raw": clean(v[7]), "law_name_raw": law_name}
        if irritant == "●eye":
            codes["irritant_scope"] = "eye"
        when = clean(v[8])
        split = re.fullmatch(r"(R[0-9.]+)（皮膚刺激性有害物質）\s*(R[0-9.]+)（皮膚吸収性有害物質）", when)
        if split:
            parts = [("skin_irritant", day(split.group(1)), ":irritant"),
                     ("skin_absorption", day(split.group(2)), ":absorption")]
        else:
            label = ("special_rules" if special else
                     "skin_irritant_and_absorption" if irritant and absorbed else
                     "skin_irritant" if irritant else "skin_absorption")
            parts = [(label, day(v[8]), "")]
        for designation, start, suffix in parts:
            # The list's own name sets the range where it is narrower than the law's.
            yield entry(spec, "SKIN", row, ghs_name, [law_name], clean(v[0]), designation,
                        codes, note, start, f":{row}{suffix}" if clean(v[0]) == "－" else suffix)


BUILD = {"exposure": exposure, "carcinogen": carcinogen, "skin": skin}


def transform(path, kind, retrieved):
    spec = LISTS[kind]
    entries = list(BUILD[kind](spec, table(path, spec)))
    seen = {}
    for e in entries:
        seen[e["id"]] = seen.get(e["id"], 0) + 1
        if seen[e["id"]] > 1:
            e["id"] += f":row{e['codes']['source_row']}"
    provenance = source(path, "Ministry of Health, Labour and Welfare (MHLW)", spec["title"],
                        spec["url"], TERMS, retrieved, "")
    provenance["transformation"] = (
        "Edited by chemilva, not endorsed by the source publisher. Rows converted to entries; merged cells "
        "repeated per CAS row; condition notes retained. Coverage after retrieval is an announced-amendment "
        "projection, not a currency guarantee.")
    result = snapshot(spec["law"], provenance, entries, spec["start"], tomorrow(spec["last"]))
    result["coverage_basis"] = "enacted_projection"
    stamp_snapshot(result)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("list", choices=LISTS)
    parser.add_argument("input", type=Path)
    parser.add_argument("--retrieved-on", required=True)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    result = transform(args.input, args.list, args.retrieved_on)
    write_snapshot(args.output, result)
    print(f"{result['law']}: {len(result['entries'])} entries")


if __name__ == "__main__":
    main()
