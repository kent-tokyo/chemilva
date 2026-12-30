#!/usr/bin/env python3
"""Opt-in cross-check of chemilva-classify against go-clp (Apache-2.0).

Generates synthetic mixtures (no real product data), runs both engines and
compares the endpoints both implement. Differences are listed, not hidden: a
difference is either a defect in one engine or a documented design choice.

    python3 compare.py CHEMILVA_BINARY GO_HELPER_BINARY [--cases N] [--seed S]

Build the helper once with `GOFLAGS=-mod=mod go build -o /tmp/xcheck .` in this
directory (needs network access to fetch go-clp v0.1.0). CI runs it weekly and
on changes to the classifier (.github/workflows/classification-accuracy.yml).
"""
import argparse
import collections
import json
import random
import subprocess
import sys

# chemilva endpoint -> (go-clp class, categories an ingredient may carry)
SPECS = {
    "acute_toxicity_oral": ("Acute Tox. oral", ["1", "2", "3", "4"]),
    "skin_corrosion_irritation": ("Skin Corr.", ["1A", "1B", "1C", "1"]),
    "serious_eye_damage_irritation": ("Eye Dam.", ["1"]),
    "respiratory_sensitization": ("Resp. Sens.", ["1", "1A", "1B"]),
    "skin_sensitization": ("Skin Sens.", ["1", "1A", "1B"]),
    "germ_cell_mutagenicity": ("Muta.", ["1A", "1B", "2"]),
    "carcinogenicity": ("Carc.", ["1A", "1B", "2"]),
    "reproductive_toxicity": ("Repr.", ["1A", "1B", "2"]),
    "stot_single": ("STOT SE", ["1", "2"]),
    "stot_repeated": ("STOT RE", ["1", "2"]),
    "aspiration_hazard": ("Asp. Tox.", ["1"]),
    "aquatic_acute": ("Aquatic Acute", ["1"]),
    "aquatic_chronic": ("Aquatic Chronic", ["1", "2", "3", "4"]),
}
# go-clp output class prefix -> chemilva endpoint
GO_OUT = {
    "Acute Tox.": "acute_toxicity_oral",
    "Skin Corr.": "skin_corrosion_irritation",
    "Skin Irrit.": "skin_corrosion_irritation",
    "Eye Dam.": "serious_eye_damage_irritation",
    "Eye Irrit.": "serious_eye_damage_irritation",
    "Resp. Sens.": "respiratory_sensitization",
    "Skin Sens.": "skin_sensitization",
    "Muta.": "germ_cell_mutagenicity",
    "Carc.": "carcinogenicity",
    "Repr.": "reproductive_toxicity",
    "STOT SE": "stot_single",
    "STOT RE": "stot_repeated",
    "Asp. Tox.": "aspiration_hazard",
    "Aquatic Acute": "aquatic_acute",
    "Aquatic Chronic": "aquatic_chronic",
}
LIMITS = [1, 3, 5, 10, 20, 25, 30, 100, 300]  # tenths of a percent


def make_case(rng, n, boundary):
    comps = []
    total = 1000  # tenths of a percent
    cuts = sorted(rng.sample(range(1, total), n - 1)) if n > 1 else []
    parts = [b - a for a, b in zip([0] + cuts, cuts + [total])]
    if boundary:
        lim = rng.choice(LIMITS)
        parts = [max(1, lim + rng.choice([-1, 0, 1]))] + [0] * (n - 1)
        rest = total - parts[0]
        for i in range(1, n):
            parts[i] = rest // (n - 1) + (1 if i <= rest % (n - 1) else 0)
    for i, tenths in enumerate(parts):
        hazards = {}
        p = 0.45 if (not boundary or i == 0) else 0.1
        for ep, (_, cats) in SPECS.items():
            if rng.random() < p:
                hazards[ep] = rng.choice(cats)
        comps.append((f"c{i}", tenths, hazards))
    return comps


def to_chemilva(case_id, comps):
    out = []
    for name, tenths, hz in comps:
        pct = f"{tenths // 10}.{tenths % 10}"
        cl = {}
        for ep, (_, cats) in SPECS.items():
            cl[ep] = f"Category {hz[ep]}" if ep in hz else "not classified"
        c = {
            "id": name,
            "basis": "mass_percent",
            "concentration": {"min": pct, "max": pct},
            "classifications": cl,
        }
        if "aquatic_acute" in hz:
            c["m_acute"] = 1
        if "aquatic_chronic" in hz and hz["aquatic_chronic"] == "1":
            c["m_chronic"] = 1
        out.append(c)
    return {
        "id": case_id,
        "complete": True,
        "state": "solid_or_liquid",
        "kinematic_viscosity_40c": 10.0,
        "components": out,
    }


def to_go(case_id, comps):
    out = []
    for name, tenths, hz in comps:
        hs = []
        for ep, cat in hz.items():
            cls = SPECS[ep][0]
            if ep == "skin_corrosion_irritation":
                cls = "Skin Corr."
            h = {"class": cls, "category": cat}
            if ep == "aquatic_acute" and cat == "1":
                h["m_acute"] = 1
            if ep == "aquatic_chronic" and cat == "1":
                h["m_chronic"] = 1
            hs.append(h)
        out.append({"name": name, "percent": tenths / 10.0, "hazards": hs})
    return {"id": case_id, "components": out, "low_viscosity": True}


def go_result(hazards):
    got = {}
    for h in hazards:
        for prefix, ep in GO_OUT.items():
            if h["class"].startswith(prefix):
                got[ep] = h["category"]
    return got


def explain(ep, mine, theirs, go_all):
    """Known, understood differences. Returns the reason or None."""
    if ep == "aquatic_chronic" and mine and theirs is None and "aquatic_acute" in go_all:
        return "go-clp returns a single aquatic class: Acute 1 hides the chronic one"
    if ep in ("stot_single", "stot_repeated") and theirs and (mine is None or mine > theirs):
        return "go-clp adds STOT ingredients of a category together; Annex I 3.8.3.4.1 and Table 3.8.3 test each ingredient"
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("chemilva")
    ap.add_argument("go_helper")
    ap.add_argument("--cases", type=int, default=2000)
    ap.add_argument("--seed", type=int, default=20261229)
    ap.add_argument("--show", type=int, default=3)
    a = ap.parse_args()
    rng = random.Random(a.seed)
    cases = []
    for i in range(a.cases):
        comps = make_case(rng, rng.randint(2, 6), boundary=(i % 2 == 1))
        cases.append((f"case-{i}", comps))
    go = subprocess.run(
        [a.go_helper],
        input=json.dumps([to_go(i, c) for i, c in cases]),
        capture_output=True,
        text=True,
        check=True,
    )
    go_out = {r["id"]: go_result(r.get("hazards") or []) for r in json.loads(go.stdout)}

    compared = agree = undetermined = 0
    diffs = collections.defaultdict(list)
    known = collections.Counter()
    for cid, comps in cases:
        doc = to_chemilva(cid, comps)
        r = subprocess.run(
            [a.chemilva, "classify", "-"],
            input=json.dumps(doc),
            capture_output=True,
            text=True,
        )
        if r.returncode != 0:
            print(f"chemilva rejected {cid}: {r.stderr.strip()[:120]}", file=sys.stderr)
            continue
        report = json.loads(r.stdout)
        for o in report["outcomes"]:
            ep = o["endpoint"]
            if ep not in SPECS:
                continue
            v = o["verdict"]
            if v["state"] == "undetermined":
                undetermined += 1
                continue
            mine = v.get("category") if v["state"] == "classified" else None
            theirs = go_out[cid].get(ep)
            # go-clp does not derive sub-categories (1A/1B/1C): compare the digit.
            norm = lambda c: c[0] if c else None
            compared += 1
            if norm(mine) == norm(theirs):
                agree += 1
            else:
                why = explain(ep, mine, theirs, go_out[cid])
                if why:
                    known[why] += 1
                else:
                    diffs[(ep, mine, theirs)].append(cid)
    print(f"compared {compared} endpoint results over {a.cases} cases; agree {agree}; "
          f"chemilva undetermined (skipped) {undetermined}")
    for why, n in known.items():
        print(f"KNOWN x{n}: {why}")
    for (ep, mine, theirs), ids in sorted(diffs.items(), key=lambda kv: -len(kv[1])):
        print(f"DIFF {ep}: chemilva={mine} go-clp={theirs} x{len(ids)} e.g. {', '.join(ids[:a.show])}")
    return 0 if not diffs else 2


if __name__ == "__main__":
    sys.exit(main())
