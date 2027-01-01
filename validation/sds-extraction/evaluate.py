#!/usr/bin/env python3
"""Measure `chemilva sds --extract`. See README.md.

    evaluate.py synthetic <chemilva binary>
    evaluate.py nist <chemilva binary> <directory of <srm>.txt> dev|test|all
"""
import json
import random
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def extract(binary, text):
    done = subprocess.run([binary, "sds", "-", "--extract"], input=text.encode(),
                          capture_output=True, timeout=60, check=True)
    return json.loads(done.stdout)


def number(value):
    return None if value is None else float(value)


def got(component):
    field = component["concentration"]
    b = field["bounds"]
    return {
        "name": component["name"],
        "cas": component["cas"]["value"],
        "cas_state": component["cas"]["state"],
        "state": field["state"],
        "min": number(b["min"]) if b else None,
        "max": number(b["max"]) if b else None,
        "inclusive": (b["min_inclusive"], b["max_inclusive"]) if b else None,
        "unit": b["unit"] if b else None,
    }


class Tally(dict):
    def add(self, key, ok):
        pair = self.setdefault(key, [0, 0])
        pair[0] += bool(ok)
        pair[1] += 1


def pair_up(truth, found):
    """Match by CAS number, else by name; each answer is used once."""
    left = list(found)
    pairs = []
    for t in truth:
        key = "cas" if t.get("cas") else "name"
        match = next((f for f in left if f[key] == t.get(key)), None)
        if match is not None:
            left.remove(match)
        pairs.append((t, match))
    return pairs, left


def score(tally, truth, result, fields):
    found = [got(c) for c in result["components"]]
    pairs, extra = pair_up(truth, found)
    wrong = bool(extra)
    for t, f in pairs:
        tally.add("rows_recall", f is not None)
        if f is None:
            wrong = True
            continue
        for field in fields:
            if field in t:
                ok = f[field] == t[field]
                tally.add(field, ok)
                wrong |= not ok
        if t.get("state") in ("withheld", "not_stated"):
            tally.add("withheld_not_filled", f["min"] is None and f["max"] is None)
    for f in found:
        tally.add("rows_precision", f not in extra)
    complete = result["status"] == "complete"
    tally.add("complete_documents", complete)
    # The two figures that must be zero.
    tally.setdefault("false_complete", [0, 0])
    tally["false_complete"][0] += complete and wrong
    tally["false_complete"][1] += 1
    return wrong


# Synthetic products. Nothing here is taken from a real SDS, and none of it
# shares code with the reader.
SUBSTANCES = [("108-88-3", "Toluene", "トルエン", "甲苯", "톨루엔"),
              ("64-17-5", "Ethanol", "エタノール", "乙醇", "에탄올"),
              ("67-64-1", "Acetone", "アセトン", "丙酮", "아세톤"),
              ("7732-18-5", "Water", "水", "水", "물"),
              ("111-76-2", "2-Butoxyethanol", "エチレングリコールモノブチルエーテル", "乙二醇单丁醚", "2-부톡시에탄올"),
              ("7697-37-2", "Nitric acid", "硝酸", "硝酸", "질산")]
LANGUAGES = {
    "en": (1, "3. COMPOSITION AND INFORMATION ON INGREDIENTS", "4. FIRST AID MEASURES",
           ("Chemical name", "CAS number", "Concentration (wt%)"), "trade secret", "balance",
           ("Chemical name", "CAS number", "Concentration")),
    "ja": (2, "３．組成及び成分情報", "４．応急措置", ("成分名", "CAS番号", "含有量（質量%）"), "営業秘密", "残部",
           ("化学名又は一般名", "CAS番号", "濃度又は濃度範囲")),
    "zh": (3, "第3部分 成分/组成信息", "第4部分 急救措施", ("组分名称", "CAS号", "含量（质量%）"), "商业秘密", "余量",
           ("化学品名称", "CAS号", "含量")),
    "ko": (4, "3. 구성성분의 명칭 및 함유량", "4. 응급조치 요령", ("화학물질명", "CAS번호", "함유량(wt%)"), "영업비밀", "잔부",
           ("화학물질명", "CAS번호", "함유량")),
}
AMOUNTS = [  # written, min, max, inclusive
    ("10-20", 10, 20, (True, True)), ("5", 5, 5, (True, True)), ("≥ 30 - < 40", 30, 40, (True, False)),
    ("<1", None, 1, (True, False)), ("≤0.5", None, 0.5, (True, True)), ("1~5", 1, 5, (True, True)),
    ("> 60", 60, None, (False, True)), ("0.1", 0.1, 0.1, (True, True)),
]
LAYOUTS = ["table", "spaced", "wrapped", "form", "withheld", "balance", "two_cas", "bad_cas", "prose"]


def synthetic(language, layout, rng):
    column, start, end, captions, secret, balance, labels = LANGUAGES[language]
    rows = []
    for entry in rng.sample(SUBSTANCES, 3):
        written, low, high, inclusive = rng.choice(AMOUNTS)
        rows.append({"cas": entry[0], "name": entry[column], "written": written, "cas_state": "stated",
                     "state": "stated", "min": low, "max": high, "inclusive": inclusive})
    if layout == "withheld":
        rows[1].update(cas=None, cas_state="withheld", written_cas=secret)
    if layout == "balance":
        rows[2].update(written=balance, state="balance", min=None, max=None, inclusive=None)
    if layout == "bad_cas":
        head, check = rows[0]["cas"].rsplit("-", 1)
        rows[0].update(cas=f"{head}-{(int(check) + 1) % 10}", cas_state="invalid")
    lines = [start]
    if layout == "form":
        for r in rows:
            lines += [f"{labels[0]}  {r['name']}", f"{labels[1]}  {r['cas']}", f"{labels[2]}  {r['written']}%"]
        for r in rows:
            r["unit"] = "percent" if r["min"] is not None or r["max"] is not None else None
    else:
        gap = "    " if layout == "spaced" else "\t"
        lines.append(gap.join(captions))
        for r in rows:
            cas = r["cas"] or r["written_cas"]
            r["unit"] = "mass_percent" if r["state"] == "stated" else None
            if layout == "wrapped":
                lines += [r["name"], gap.join([cas, r["written"]])]
            else:
                lines.append(gap.join([r["name"], cas, r["written"]]))
    if layout == "two_cas":
        lines.append("\t".join(["X", "71-43-2, 100-41-4", "5"]))
        for cas in ("71-43-2", "100-41-4"):
            rows.append({"cas": cas, "cas_state": "stated", "state": "ambiguous", "min": None, "max": None})
    if layout == "prose":
        lines.append({"en": "Other substances below the limit may be present.",
                      "ja": "このほかに微量の成分を含む場合があります。",
                      "zh": "可能还含有其他微量成分。", "ko": "기타 미량 성분이 포함될 수 있습니다."}[language])
    lines.append(end)
    return "\n".join(lines), rows


def run_synthetic(binary):
    fields = ["name", "cas", "cas_state", "state", "min", "max", "inclusive", "unit"]
    tally = Tally()
    wrong = []
    for seed in range(5):
        rng = random.Random(seed)
        for language in LANGUAGES:
            for layout in LAYOUTS:
                text, truth = synthetic(language, layout, rng)
                result = extract(binary, text)
                if score(tally, truth, result, fields):
                    wrong.append(f"{language}/{layout}/{seed}")
                # A line of prose about other ingredients is never passed over.
                if layout == "prose":
                    tally.add("unread_reported", len(result["unread"]) == 1)
    return {"documents": sum(1 for _ in range(5) for _ in LANGUAGES for _ in LAYOUTS),
            "figures": tally, "wrong": wrong}


def run_nist(binary, directory, split):
    cases = json.loads((ROOT / "validation/nist-sds/cases.json").read_text())["cases"]
    picked = [c for i, c in enumerate(cases) if split == "all" or (i % 2 == 0) == (split == "dev")]
    tally = Tally()
    wrong = []
    for case in picked:
        result = extract(binary, (Path(directory) / f"{case['srm']}.txt").read_text())
        truth = []
        for c in case["components"]:
            # Without a number the SDS states a balance or nothing to compare.
            row = {"cas": c["cas"]}
            if c["percent"]:
                row["min"], row["max"] = (number(v) for v in c["percent"])
            truth.append(row)
        # The frozen values write a bound as the closed interval to 0 or 100,
        # and a balance as a range; compare in that form.
        for c in result["components"]:
            b = c["concentration"]["bounds"]
            if c["concentration"]["state"] == "balance":
                b = c["concentration"]["bounds"] = {
                    "min": None, "max": None, "min_inclusive": True,
                    "max_inclusive": True, "unit": "unstated"}
            if b:
                b["min"] = b["min"] or "0"
                b["max"] = b["max"] or "100"
        if score(tally, truth, result, ["cas", "min", "max"]):
            wrong.append(case["srm"])
    return {"documents": len(picked), "figures": tally, "wrong": wrong}


if __name__ == "__main__":
    mode, binary, *rest = sys.argv[1:]
    report = run_synthetic(binary) if mode == "synthetic" else run_nist(binary, *rest)
    print(json.dumps(report, ensure_ascii=False, indent=1))
    zero = report["figures"]["false_complete"][0]
    filled = report["figures"].get("withheld_not_filled", [0, 0])
    sys.exit(1 if zero or filled[0] != filled[1] else 0)
