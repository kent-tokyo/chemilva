#!/usr/bin/env python3
"""Independent reference for the JIS Z 7252 mixture rules, and the cases built on it.

The tables are transcribed from the Ministry of Health, Labour and Welfare
document "GHSにおける混合物の有害性分類の考え方"
(https://www.mhlw.go.jp/content/11201000/001250618.pdf), by slide:

    slide  8  Tables 2, 3   germ cell mutagenicity, carcinogenicity
    slide  9  Table 4       reproductive toxicity
    slide 11  Table 5       respiratory and skin sensitisation (solids and liquids)
    slide 12  Table 6       STOT single and repeated exposure
    slide 13  Tables 7, 8   acute toxicity: formula 1, ATE ranges, conversion values
    slide 14  formula 2     unknown ingredients above 10 %
    slide 15  Table 9       skin corrosion / irritation, additivity
    slide 16  Table 11      serious eye damage / eye irritation, additivity
    slide 17                aspiration

It does not import or call the engine. `cases.json` holds 50 cases derived by
hand and the cases `build()` generates from these tables; `--check` fails when
the file differs from what this script computes.

    python3 reference.py --write   # regenerate cases.json
    python3 reference.py --check   # compare, for CI and for cargo test's data
"""
import json
import pathlib
import sys
from fractions import Fraction as F

HERE = pathlib.Path(__file__).parent
DOC = "https://www.mhlw.go.jp/content/11201000/001250618.pdf"

# slide 8-9, 11: component class -> (mixture class, limit in percent). A component
# is counted when its concentration reaches the limit.
LIMITS = {
    "germ_cell_mutagenicity": {"1A": ("1A", F(1, 10)), "1B": ("1B", F(1, 10)), "2": ("2", F(1))},
    "carcinogenicity": {"1A": ("1A", F(1, 10)), "1B": ("1B", F(1, 10)), "2": ("2", F(1))},
    "reproductive_toxicity": {"1A": ("1A", F(3, 10)), "1B": ("1B", F(3, 10)), "2": ("2", F(3))},
    "respiratory_sensitization": {"1": ("1", F(1)), "1A": ("1A", F(1, 10)), "1B": ("1B", F(1))},
    "skin_sensitization": {"1": ("1", F(1)), "1A": ("1A", F(1, 10)), "1B": ("1B", F(1))},
}
SLIDE = {"germ_cell_mutagenicity": (8, "Table 2"), "carcinogenicity": (8, "Table 3"),
         "reproductive_toxicity": (9, "Table 4"), "respiratory_sensitization": (11, "Table 5"),
         "skin_sensitization": (11, "Table 5"), "stot_single": (12, "Table 6"),
         "stot_repeated": (12, "Table 6"), "skin_corrosion_irritation": (15, "Table 9"),
         "serious_eye_damage_irritation": (16, "Table 11"), "aspiration_hazard": (17, "aspiration text"),
         "acute_toxicity_oral": (13, "Tables 7, 8, formula 1, 2")}
ORDER = ["1A", "1", "1B", "2"]  # most severe first


def worst(cats):
    cats = [c for c in cats if c]
    return min(cats, key=ORDER.index) if cats else None


def by_limits(endpoint, comps):
    table = LIMITS[endpoint]
    return worst(table[cat][0] for cat, x in comps if cat in table and x >= table[cat][1])


def stot(comps):  # slide 12, Table 6
    out = []
    for cat, x in comps:
        if cat == "1":
            out.append("1" if x >= 10 else "2" if x >= 1 else None)
        elif cat == "2" and x >= 10:
            out.append("2")
    return worst(out)


def skin(comps):  # slide 15, Table 9: ingredients of at least 1 %, except corrosives
    c1 = sum(x for cat, x in comps if cat == "1")
    c2 = sum(x for cat, x in comps if cat == "2" and x >= 1)
    if c1 >= 5:
        return "1"
    if c1 >= 1 or 10 * c1 + c2 >= 10:
        return "2"
    return None


def eye(comps):  # slide 16, Table 11
    c1 = sum(x for cat, x in comps if cat == "1")
    c2 = sum(x for cat, x in comps if cat == "2" and x >= 1)
    if c1 >= 3:
        return "1"
    if c1 >= 1 or 10 * c1 + c2 >= 10:
        return "2"
    return None


def aspiration(comps, viscosity):  # slide 17
    total = sum(x for cat, x in comps if cat == "1" and x >= 1)
    return "1" if total >= 10 and viscosity <= F("20.5") else None


ORAL_LIMITS = [F(5), F(50), F(300), F(2000)]  # Table 7, upper bound of categories 1-4
ORAL_CONVERSION = {"1": F("0.5"), "2": F(5), "3": F(100), "4": F(500)}  # Table 8


def acute(comps):  # slide 13-14. comps: (ate or None, percent); None = no data
    known = [(a, x) for a, x in comps if a is not None]
    unknown = sum(x for a, x in comps if a is None)
    if not known:
        return None
    numerator = 100 - unknown if unknown > 10 else F(100)
    if unknown > 10 and numerator <= 0:
        return None
    ate = numerator / sum(x / a for a, x in known)
    for i, bound in enumerate(ORAL_LIMITS):
        if ate <= bound:
            return str(i + 1)
    return None


def percent(x):
    x = F(x)
    text = f"{float(x):.6f}".rstrip("0").rstrip(".")
    assert F(text) == x, x
    return text


def component(cid, endpoint, cat, x, ate=None, known=True):
    comp = {"id": cid, "basis": "mass_percent",
            "concentration": {"min": percent(x), "max": percent(x)}, "classifications": {}}
    if ate is not None:
        comp["ate"] = {"oral": float(ate)}
    elif cat is not None:
        comp["classifications"][endpoint] = "not classified" if cat == "-" else f"Category {cat}"
    return comp


def case(cid, endpoint, description, parts, expected, viscosity=None, filler=True):
    """parts: (id, category, percent). The rest is water, which states 'not classified'."""
    comps = [component(i, endpoint, c, x) for i, c, x in parts]
    rest = 100 - sum(F(x) for _, _, x in parts)
    if filler and rest > 0:
        comps.append(component("water", endpoint, "-", rest))
    doc = {"id": cid, "complete": True, "state": "solid_or_liquid", "components": comps}
    if viscosity is not None:
        doc["kinematic_viscosity_40c"] = float(viscosity)
    slide, table = SLIDE[endpoint]
    return {"id": cid, "description": description, "source": {"document": DOC, "slide": slide, "table": table},
            "endpoint": endpoint, "mixture": doc, "expected": expected, "derived_by": "reference.py"}


def build():
    out = []
    # slides 8-9, 11: one ingredient per class, around each limit, plus pairs
    for ep, table in LIMITS.items():
        for cat, (_, limit) in table.items():
            for tag, x in zip(("below", "at", "above", "twice"), (limit - F(1, 100) if limit < 1 else limit - F(1, 10), limit, limit + F(1, 10), limit * 2)):
                out.append(case(f"g-{ep}-{cat}-{tag}", ep, f"Category {cat} ingredient {tag} its limit",
                                [("x", cat, x)], by_limits(ep, [(cat, x)])))
        cats = list(table)
        for a in cats:
            for b in cats:
                if a >= b:
                    continue
                xa, xb = table[a][1], table[b][1]
                for tag, ya, yb in (("both-at", xa, xb), ("a-only", xa, xb - F(1, 100)),
                                    ("b-only", xa - F(1, 100), xb), ("neither", xa - F(1, 100), xb - F(1, 100))):
                    out.append(case(f"g-{ep}-{a}-{b}-{tag}", ep, f"Categories {a} and {b}: {tag}",
                                    [("a", a, ya), ("b", b, yb)], by_limits(ep, [(a, ya), (b, yb)])))
    # slide 12, Table 6
    for ep in ("stot_single", "stot_repeated"):
        for cat, grid in (("1", (F("0.99"), F(1), F("5"), F("9.99"), F(10), F(25))),
                          ("2", (F("0.99"), F(1), F("9.99"), F(10), F(30)))):
            for x in grid:
                out.append(case(f"g-{ep}-{cat}-{x}", ep, f"Category {cat} ingredient at {x} %", [("x", cat, x)], stot([(cat, x)])))
        for x1, x2 in ((F("9.99"), F("9.99")), (F("10"), F("10")), (F("0.99"), F(10)), (F("5"), F("5"))):
            out.append(case(f"g-{ep}-1and2-{x1}-{x2}", ep, f"Category 1 at {x1} %, category 2 at {x2} %",
                            [("a", "1", x1), ("b", "2", x2)], stot([("1", x1), ("2", x2)])))
    # slide 15, Table 9 and slide 16, Table 11: additivity with the weight of 10
    for ep, fn, c1_limit in (("skin_corrosion_irritation", skin, F(5)), ("serious_eye_damage_irritation", eye, F(3))):
        for c1 in (F(0), F("0.5"), F("0.99"), F(1), F("1.5"), F(2), c1_limit - F("0.01"), c1_limit):
            for c2 in (F(0), F("0.5"), F(1), F("4"), F("5"), F("9.99"), F(10)):
                if c1 == 0 and c2 == 0:
                    continue
                parts = ([("c", "1", c1)] if c1 else []) + ([("i", "2", c2)] if c2 else [])
                out.append(case(f"g-{ep}-{c1}-{c2}", ep, f"Category 1 {c1} %, category 2 {c2} %",
                                parts, fn([("1", c1), ("2", c2)])))
        out.append(case(f"g-{ep}-two-corrosives", ep, "two category 1 ingredients add up",
                        [("a", "1", c1_limit / 2), ("b", "1", c1_limit / 2)], fn([("1", c1_limit / 2), ("1", c1_limit / 2)])))
        out.append(case(f"g-{ep}-two-irritants", ep, "two category 2 ingredients of 5 % add up",
                        [("a", "2", F(5)), ("b", "2", F(5))], fn([("2", F(5)), ("2", F(5))])))
    # slide 17: aspiration, with the viscosity at 40 degrees C
    for visc in (F("20.5"), F("20.6"), F(5), F(100)):
        for x in (F("9.99"), F(10), F(15)):
            out.append(case(f"g-asp-{x}-{visc}", "aspiration_hazard", f"Category 1 ingredient {x} %, viscosity {visc}",
                            [("x", "1", x)], aspiration([("1", x)], visc), viscosity=visc))
    for xs in ((F(5), F(5)), (F("4.99"), F(5)), (F(6), F(4)), (F("0.9"), F(10))):
        parts = [(f"x{i}", "1", x) for i, x in enumerate(xs)]
        out.append(case(f"g-asp-sum-{'-'.join(map(str, xs))}", "aspiration_hazard", f"Category 1 ingredients {xs} % add up",
                        parts, aspiration([("1", x) for x in xs], F(10)), viscosity=10))
    # slides 13-14: acute toxicity by formula 1 and 2, oral route
    for ate in (F(1), F(5), F("5.01"), F(50), F("50.01"), F(300), F("300.01"), F(2000), F("2000.01"), F(5000)):
        out.append(acute_case(f"g-acute-single-{ate}", [(ate, F(100))]))
    for a1, a2, x1 in ((F(100), F(2000), F(50)), (F(50), F(2000), F(10)), (F(300), F(5000), F(50)), (F(5), F(5000), F(5)),
                       (F(500), F(500), F(30)), (F(250), F(1000), F(80)), (F(20), F(2000), F(40))):
        out.append(acute_case(f"g-acute-pair-{a1}-{a2}-{x1}", [(a1, x1), (a2, 100 - x1)]))
    for ate, x, unknown in ((F(280), F("89.9"), F("10.1")), (F(280), F(90), F(10)), (F(250), F(80), F(20)),
                            (F(250), F(95), F(5)), (F(250), F(50), F(50)), (F(1500), F(85), F(15)), (F(40), F(90), F(10)),
                            (F(40), F("89.9"), F("10.1")), (F(40), F(70), F(30))):
        out.append(acute_case(f"g-acute-unknown-{ate}-{unknown}", [(ate, x), (None, unknown)]))
    for conv, cats in (("1", ((F(40), "1"),)), ("2", ((F(40), "2"),)), ("3", ((F(60), "3"),)), ("4", ((F(90), "4"),))):
        for cat, x in ((cat, x) for x, cat in cats):
            out.append(acute_case(f"g-acute-category-{cat}-{x}", [(ORAL_CONVERSION[cat], x)], category=cat))
    return out


def acute_case(cid, parts, category=None):
    comps, rest = [], F(100)
    for i, (ate, x) in enumerate(parts):
        comp = {"id": f"c{i}", "basis": "mass_percent", "concentration": {"min": percent(x), "max": percent(x)},
                "classifications": {}}
        if ate is not None:
            comp["ate"] = {"oral": float(ate)}
        comps.append(comp)
        rest -= x
    if rest > 0:
        comps.append({"id": "water", "basis": "mass_percent", "concentration": {"min": percent(rest), "max": percent(rest)},
                      "classifications": {"acute_toxicity_oral": "not classified"}})
    doc = {"id": cid, "complete": True, "state": "solid_or_liquid", "components": comps}
    return {"id": cid, "description": "acute toxicity, oral: " + ", ".join(
        f"{'unknown' if a is None else 'ATE ' + str(a)} at {x} %" for a, x in parts),
        "source": {"document": DOC, "slide": 13, "table": "Tables 7, 8, formula 1, 2"},
        "endpoint": "acute_toxicity_oral", "mixture": doc, "expected": acute(parts), "derived_by": "reference.py"}


def recompute(c):
    """Expected category of any case in the file, from its own input."""
    m, ep = c["mixture"], c["endpoint"]
    comps = [(x["classifications"].get(ep, ""), x) for x in m["components"]]
    amount = lambda x: F(x["concentration"]["min"])
    cats = [(cat.replace("Category ", ""), amount(x)) for cat, x in comps if cat.startswith("Category")]
    if ep in LIMITS:
        return by_limits(ep, cats)
    if ep in ("stot_single", "stot_repeated"):
        return stot(cats)
    if ep == "skin_corrosion_irritation":
        return skin(cats)
    if ep == "serious_eye_damage_irritation":
        return eye(cats)
    if ep == "aspiration_hazard":
        return aspiration(cats, F(str(m.get("kinematic_viscosity_40c", 0))))
    if ep == "acute_toxicity_oral":
        return acute([(F(str(x["ate"]["oral"])) if "ate" in x else None, amount(x))
                      for x in m["components"] if x["id"] != "water"])
    raise KeyError(ep)


def main():
    path = HERE / "cases.json"
    data = json.loads(path.read_text())
    hand = [c for c in data["cases"] if c.get("derived_by") != "reference.py"]
    wrong = [c["id"] for c in hand if recompute(c) != c["expected"]]
    if wrong:
        print("hand-derived cases that the reference does not reproduce:", wrong)
        return 1
    built = build()
    for c in built:
        assert recompute(c) == c["expected"], c["id"]
    ids = [c["id"] for c in hand + built]
    assert len(ids) == len(set(ids)), "duplicate case ids"
    data["cases"] = hand + built
    data["note"] = (
        "Expected categories come from the cited tables of the Ministry of Health, Labour and Welfare document "
        "'GHSにおける混合物の有害性分類の考え方' (JIS Z 7252:2019), never from chemilva's output. "
        f"The first {len(hand)} were derived by hand; the others are built by reference.py, which transcribes the tables, "
        "does not call the engine, and reproduces the hand-derived ones. The unknown ingredient states no acute toxicity.")
    text = json.dumps(data, ensure_ascii=False, indent=1) + "\n"
    if "--write" in sys.argv:
        path.write_text(text)
        print(f"{len(hand)} hand-derived + {len(built)} built = {len(hand) + len(built)} cases")
        return 0
    if path.read_text() != text:
        print("cases.json differs from what reference.py builds; run it with --write")
        return 1
    print(f"{len(hand) + len(built)} cases, all reproduced")
    return 0


if __name__ == "__main__":
    sys.exit(main())
