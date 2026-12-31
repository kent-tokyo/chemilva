#!/usr/bin/env python3
"""Opt-in cross-check of chemilva-classify against go-clp (Apache-2.0).

Generates synthetic mixtures (no real product data), runs both engines and
compares the endpoints both implement. Every result is counted in exactly one
bucket; a difference is either a defect in one engine or a documented design
choice with a condition computed from the input. Nothing is hidden.

    python3 compare.py CHEMILVA_BINARY GO_HELPER_BINARY [--cases N] [--range-cases N]
        [--out results.json] [--check results.json]

Build the helper once with `go build -o /tmp/xcheck .` in this directory
(needs network access to fetch go-clp v0.1.0). CI runs it weekly and on changes
to the classifier (.github/workflows/classification-accuracy.yml).

Four parts, all deterministic for a seed:

  single   mixtures of single concentrations, every ingredient states every
           endpoint (13 endpoints per mixture)
  ranges   mixtures with concentration ranges: sampled compositions inside the
           ranges are classified by go-clp and checked against the verdict
  missing  the same mixtures with information removed: a result that was
           reached must not turn into "not classified"
  invalid  inputs that must be refused or held, never classified
"""
import argparse
import collections
import json
import random
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor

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
ENDPOINTS = list(SPECS)
CHEMILVA = None  # set in each worker


def pct(tenths):
    return f"{tenths // 10}.{tenths % 10}"


def digit(c):
    return c[0] if c else None


def severity(c):
    """Higher is more severe. Category 1 (1A, 1B, 1C) is the most severe."""
    return 0 if c is None else 10 - int(c[0])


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
        comps.append({"id": f"c{i}", "tenths": tenths, "hazards": hazards})
    return comps


def to_chemilva(case_id, comps, ranges=None, complete=True, drop=None):
    """`ranges`: id -> (lo, hi) in tenths. `drop`: (component id, endpoint or None)."""
    out = []
    for c in comps:
        hz = c["hazards"]
        lo, hi = (ranges or {}).get(c["id"], (c["tenths"], c["tenths"]))
        cl = {}
        for ep, (_, cats) in SPECS.items():
            if drop and drop[0] == c["id"] and drop[1] in (None, ep):
                continue
            cl[ep] = f"Category {hz[ep]}" if ep in hz else "not classified"
        comp = {
            "id": c["id"],
            "basis": "mass_percent",
            "concentration": {"min": pct(lo), "max": pct(hi)},
            "classifications": cl,
        }
        if "aquatic_acute" in hz:
            comp["m_acute"] = 1
        if hz.get("aquatic_chronic") == "1":
            comp["m_chronic"] = 1
        out.append(comp)
    return {
        "id": case_id,
        "complete": complete,
        "state": "solid_or_liquid",
        "kinematic_viscosity_40c": 10.0,
        "components": out,
    }


def to_go(case_id, comps, at=None):
    """`at`: id -> tenths, a point inside the ranges (default: the stated value)."""
    out = []
    for c in comps:
        tenths = (at or {}).get(c["id"], c["tenths"])
        hs = []
        for ep, cat in c["hazards"].items():
            cls = SPECS[ep][0]
            h = {"class": cls, "category": cat}
            if ep == "aquatic_acute" and cat == "1":
                h["m_acute"] = 1
            if ep == "aquatic_chronic" and cat == "1":
                h["m_chronic"] = 1
            hs.append(h)
        out.append({"name": c["id"], "percent": tenths / 10.0, "hazards": hs})
    return {"id": case_id, "components": out, "low_viscosity": True}


def go_result(hazards):
    got = {}
    for h in hazards:
        for prefix, ep in GO_OUT.items():
            if h["class"].startswith(prefix):
                got[ep] = h["category"]
    return got


def run_go(helper, items):
    r = subprocess.run([helper], input=json.dumps(items), capture_output=True, text=True, check=True)
    return {x["id"]: go_result(x.get("hazards") or []) for x in json.loads(r.stdout)}


def run_chemilva(doc):
    """(report, error). A refusal is an error string, never a classification."""
    r = subprocess.run([CHEMILVA, "classify", "-"], input=json.dumps(doc), capture_output=True, text=True)
    if r.returncode != 0:
        return None, (r.stderr.strip() or "refused")[:200]
    return json.loads(r.stdout), None


def init_worker(path):
    global CHEMILVA
    CHEMILVA = path


def verdicts(report):
    return {o["endpoint"]: o["verdict"] for o in report["outcomes"] if o["endpoint"] in SPECS}


# ---- independent expectations -------------------------------------------------

def stot_expected(comps, ep):
    """Table 3.8.3 / 3.9.4 applied to each ingredient (tenths of a percent)."""
    c1 = [c["tenths"] for c in comps if c["hazards"].get(ep) == "1"]
    c2 = [c["tenths"] for c in comps if c["hazards"].get(ep) == "2"]
    if any(t >= 100 for t in c1):
        return "1"
    if any(t >= 10 for t in c1) or any(t >= 100 for t in c2):
        return "2"
    return None


def explain(ep, mine, theirs, go_all, comps, mine_all):
    """Known, understood differences, decided from the input. Returns an id or None.

    `mine_all`: chemilva verdict per endpoint, or None when comparing a sampled
    point of a range (then only conditions on go-clp and the input are used).
    """
    if ep == "aquatic_chronic" and theirs is None and "aquatic_acute" in go_all:
        if mine_all is None or (
            mine is not None and mine_all.get("aquatic_acute", {}).get("state") == "classified"
        ):
            return "aquatic-single-class"
    if ep == "aspiration_hazard" and theirs == "1" and mine is None:
        # chemilva leaves out ingredients below the 1 % relevant-ingredient
        # limit; go-clp adds them to the 10 % total.
        every = sum(c["tenths"] for c in comps if c["hazards"].get(ep) == "1")
        relevant = sum(c["tenths"] for c in comps if c["hazards"].get(ep) == "1" and c["tenths"] >= 10)
        if every >= 100 and relevant < 100:
            return "aspiration-small-ingredients"
    if ep in ("stot_single", "stot_repeated") and severity(theirs) > severity(mine):
        sources = [c for c in comps if c["hazards"].get(ep) in ("1", "2")]
        expected = stot_expected(comps, ep)
        if len(sources) >= 2 and severity(theirs) > severity(expected) and (mine_all is None or mine == expected):
            return "stot-summed"
    return None


# ---- single concentrations ----------------------------------------------------

def bucket_single(args):
    cid, comps, go = args
    report, err = run_chemilva(to_chemilva(cid, comps))
    res = []
    if err:
        return [(ep, "rejected", None, None) for ep in ENDPOINTS]
    v = verdicts(report)
    for ep in ENDPOINTS:
        verdict = v[ep]
        if verdict["state"] == "undetermined":
            res.append((ep, "undetermined", None, None))
            continue
        mine = verdict.get("category") if verdict["state"] == "classified" else None
        theirs = go.get(ep)
        if digit(mine) == digit(theirs):
            res.append((ep, "agree" if mine == digit(mine) else "subcategory", None, None))
            continue
        why = explain(ep, mine, theirs, go, comps, v)
        if why:
            res.append((ep, "known", why, None))
        else:
            res.append((ep, "unexplained", None, f"{cid} {ep} chemilva={mine} go-clp={theirs}"))
    return res


def tally(rows, kinds):
    per = {ep: collections.Counter() for ep in ENDPOINTS}
    known = collections.Counter()
    unexplained = []
    for ep, kind, why, detail in rows:
        per[ep][kind] += 1
        if why:
            known[why] += 1
        if detail:
            unexplained.append(detail)
    total = collections.Counter()
    for ep in ENDPOINTS:
        total.update(per[ep])
    return per, known, unexplained, total


def part_single(a, pool):
    rng = random.Random(a.seed)
    cases = []
    for i in range(a.cases):
        cases.append((f"case-{i}", make_case(rng, rng.randint(2, 6), boundary=(i % 2 == 1))))
    go = run_go(a.go_helper, [to_go(i, c) for i, c in cases])
    rows = [r for res in pool.map(bucket_single, [(i, c, go[i]) for i, c in cases], chunksize=50) for r in res]
    per, known, unexplained, total = tally(rows, None)
    return {
        "cases": a.cases,
        "results": len(rows),
        "agree": total["agree"],
        "subcategory_not_compared": total["subcategory"],
        "known_differences": dict(sorted(known.items())),
        "unexplained_differences": len(unexplained),
        "undetermined": total["undetermined"],
        "rejected": total["rejected"],
        "per_endpoint": {ep: dict(sorted(per[ep].items())) for ep in ENDPOINTS},
    }, unexplained, cases


# ---- concentration ranges -----------------------------------------------------

def make_range_case(rng, i):
    comps = make_case(rng, rng.randint(2, 6), boundary=(i % 2 == 1))
    ranges = {}
    for c in comps:
        w = rng.choice([0.0, 0.05, 0.2, 0.5])
        t = c["tenths"]
        lo, hi = max(0, round(t * (1 - w))), min(1000, round(t * (1 + w)))
        if i % 2 == 1 and c is comps[0]:
            lo, hi = max(0, t - 2), min(1000, t + 2)  # the range spans a limit
        ranges[c["id"]] = (lo, hi)
    return comps, ranges


def sample_point(rng, comps, ranges, kind):
    ids = [c["id"] for c in comps]
    if kind == "uniform":
        x = {k: rng.randint(*ranges[k]) for k in ids}
    elif kind == "corner":
        x = {k: rng.choice(ranges[k]) for k in ids}
    else:  # one component pushed to an end, the others from the nominal value
        x = {c["id"]: min(max(c["tenths"], ranges[c["id"]][0]), ranges[c["id"]][1]) for c in comps}
        k = rng.choice(ids)
        x[k] = ranges[k][0] if kind == "low" else ranges[k][1]
    # Move the sum to exactly 100 % within the ranges, in random order.
    order = ids[:]
    rng.shuffle(order)
    delta = 1000 - sum(x.values())
    for k in order:
        if delta == 0:
            break
        lo, hi = ranges[k]
        step = min(hi - x[k], delta) if delta > 0 else max(lo - x[k], delta)
        x[k] += step
        delta -= step
    assert delta == 0 and all(ranges[k][0] <= x[k] <= ranges[k][1] for k in ids)
    return x


POINT_KINDS = ["uniform"] * 8 + ["corner"] * 8 + ["low"] * 2 + ["high"] * 2


def part_ranges(a, pool):
    rng = random.Random(a.seed + 1)
    cases, go_in, points = [], [], {}
    for i in range(a.range_cases):
        comps, ranges = make_range_case(rng, i)
        cid = f"range-{i}"
        cases.append((cid, comps, ranges))
        pts = [sample_point(rng, comps, ranges, k) for k in POINT_KINDS]
        points[cid] = pts
        for j, x in enumerate(pts):
            go_in.append(to_go(f"{cid}/{j}", comps, x))
    go = run_go(a.go_helper, go_in)
    jobs = [(cid, comps, ranges, points[cid], [go[f"{cid}/{j}"] for j in range(len(POINT_KINDS))]) for cid, comps, ranges in cases]
    stats = collections.Counter()
    unexplained = []
    per = {ep: collections.Counter() for ep in ENDPOINTS}
    for res in pool.map(check_range_case, jobs, chunksize=20):
        for ep, kind, detail, n_points, n_known in res:
            per[ep][kind] += 1
            stats["points_checked"] += n_points
            stats["points_known_difference"] += n_known
            if detail:
                unexplained.append(detail)
    total = collections.Counter()
    for ep in ENDPOINTS:
        total.update(per[ep])
    return {
        "cases": a.range_cases,
        "points_per_case": len(POINT_KINDS),
        "results": sum(total.values()),
        "determinate": total["determinate"],
        "held": total["held"] + total["held_tight"],
        "held_both_ends_seen": total["held_tight"],
        "undetermined_other": total["undetermined_other"],
        "refused": total["refused"],
        "points_checked": stats["points_checked"],
        "points_known_difference": stats["points_known_difference"],
        "points_outside_the_verdict": len(unexplained),
        "per_endpoint": {ep: dict(sorted(per[ep].items())) for ep in ENDPOINTS},
    }, unexplained


def check_range_case(job):
    cid, comps, ranges, pts, gos = job
    report, err = run_chemilva(to_chemilva(cid, comps, ranges))
    if err:
        return [(ep, "refused", None, 0, 0) for ep in ENDPOINTS]
    v = verdicts(report)
    out = []
    for ep in ENDPOINTS:
        verdict = v[ep]
        state = verdict["state"]
        if state == "undetermined":
            if verdict["reason"] != "straddles":
                out.append((ep, "undetermined_other", None, 0, 0))
                continue
            lo, hi = severity(verdict["at_lower"]), severity(verdict["at_upper"])
        else:
            cat = verdict.get("category") if state == "classified" else None
            lo = hi = severity(cat)
        bad, known, seen = None, 0, set()
        for x, go in zip(pts, gos):
            theirs = go.get(ep)
            s = severity(theirs)
            if lo <= s <= hi:
                seen.add(s)
                continue
            point = [dict(c, tenths=x[c["id"]]) for c in comps]
            if explain(ep, None, theirs, go, point, None):
                known += 1
            elif bad is None:
                bad = f"{cid} {ep} go-clp={theirs} outside [{verdict.get('at_lower')}, {verdict.get('at_upper')}] at {x}"
        if bad:
            out.append((ep, "determinate" if state != "undetermined" else "held", bad, len(pts), known))
        elif state == "undetermined":
            tight = lo in seen and hi in seen
            out.append((ep, "held_tight" if tight else "held", None, len(pts), known))
        else:
            out.append((ep, "determinate", None, len(pts), known))
    return out


# ---- information that is missing ----------------------------------------------

# Smallest concentration (tenths of a percent) at which an ingredient whose
# category is not stated can change the result of the endpoint.
UNKNOWN_FROM = {
    "respiratory_sensitization": 1, "skin_sensitization": 1,
    "germ_cell_mutagenicity": 1, "carcinogenicity": 1, "reproductive_toxicity": 3,
}


def check_missing(job):
    cid, comps, rng_seed = job
    rng = random.Random(rng_seed)
    base, err = run_chemilva(to_chemilva(cid, comps))
    if err:
        return []
    bv = verdicts(base)
    out = []
    # (1) one ingredient stops stating one endpoint; (2) the mixture is no longer
    # complete and an ingredient is left out.
    for ep in ENDPOINTS:
        if bv[ep]["state"] != "classified":
            continue
        big = [c for c in comps if c["tenths"] >= UNKNOWN_FROM.get(ep, 10) and ep in c["hazards"]]
        if not big:
            continue
        c = rng.choice(big)
        rep, err = run_chemilva(to_chemilva(cid, comps, drop=(c["id"], ep)))
        if err:
            out.append(("unstated", ep, "refused", cid))
            continue
        s = verdicts(rep)[ep]["state"]
        out.append(("unstated", ep, "not_classified" if s == "not_classified" else s, cid))
    if len(comps) > 2:
        c = comps[-1]
        kept = [x for x in comps if x is not c]
        doc = to_chemilva(cid, kept, complete=False)
        rep, err = run_chemilva(doc)
        if not err:
            sv = verdicts(rep)
            for ep in ENDPOINTS:
                if bv[ep]["state"] != "classified" or ep not in c["hazards"] or c["tenths"] < UNKNOWN_FROM.get(ep, 10):
                    continue
                # Without the ingredient the result may legitimately be milder, but
                # a mixture that is not complete must not be called "not classified"
                # when the unaccounted share could carry the category.
                s = sv[ep]["state"]
                out.append(("incomplete", ep, "not_classified" if s == "not_classified" else s, cid))
    return out


def part_missing(a, pool, cases):
    jobs = [(cid, comps, a.seed * 1000 + n) for n, (cid, comps) in enumerate(cases[: a.missing_cases])]
    rows = [r for res in pool.map(check_missing, jobs, chunksize=50) for r in res]
    by = collections.defaultdict(collections.Counter)
    bad = []
    for kind, ep, state, cid in rows:
        by[kind][state] += 1
        if state == "not_classified":
            bad.append(f"{cid} {ep} ({kind}): the result was lost without being held")
    return {
        "mixtures": len(jobs),
        "variants": len(rows),
        "by_variant": {k: dict(sorted(v.items())) for k, v in sorted(by.items())},
        "lost_without_being_held": len(bad),
    }, bad


# ---- inputs that must not be classified ---------------------------------------

def invalid_docs():
    base = lambda **kw: dict(
        {
            "id": "bad",
            "complete": True,
            "state": "solid_or_liquid",
            "components": [
                {"id": "a", "basis": "mass_percent", "concentration": {"min": "40", "max": "40"}, "classifications": {"skin_sensitization": "Category 1"}},
                {"id": "b", "basis": "mass_percent", "concentration": {"min": "60", "max": "60"}, "classifications": {"skin_sensitization": "not classified"}},
            ],
        },
        **kw,
    )

    def with_comp(i, **kw):
        d = base()
        d["components"][i] = dict(d["components"][i], **kw)
        return d

    docs = {
        "min-above-max": with_comp(0, concentration={"min": "50", "max": "40"}),
        "sum-above-100": with_comp(0, concentration={"min": "70", "max": "70"}),
        "complete-below-100": with_comp(1, concentration={"min": "10", "max": "10"}),
        "mole-percent": with_comp(0, basis="mole_percent"),
        "mass-and-volume": with_comp(0, basis="volume_percent"),
        "duplicate-id": with_comp(1, id="a"),
        "negative-concentration": with_comp(0, concentration={"min": "-1", "max": "40"}),
        "not-a-number": with_comp(0, concentration={"min": "forty", "max": "40"}),
        "unknown-field": with_comp(0, surprise=1),
        "negative-ate": with_comp(0, ate={"oral": -5.0}),
    }
    return docs


def part_invalid():
    held, refused, classified, rows = 0, 0, 0, {}
    for name, doc in invalid_docs().items():
        rep, err = run_chemilva(doc)
        if err:
            rows[name], refused = "refused", refused + 1
        elif any(o["verdict"]["state"] == "undetermined" for o in rep["outcomes"]) and not any(
            o["verdict"]["state"] == "classified" for o in rep["outcomes"]
        ):
            rows[name], held = "held", held + 1
        else:
            rows[name], classified = "classified", classified + 1
    return {"inputs": len(rows), "refused": refused, "held": held, "classified": classified, "by_input": rows}


# ---- main ---------------------------------------------------------------------

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("chemilva")
    ap.add_argument("go_helper")
    ap.add_argument("--cases", type=int, default=10000)
    ap.add_argument("--range-cases", type=int, default=1000)
    ap.add_argument("--missing-cases", type=int, default=2000)
    ap.add_argument("--seed", type=int, default=20261229)
    ap.add_argument("--out", help="write the results as JSON")
    ap.add_argument("--check", help="fail unless the results equal this JSON file")
    ap.add_argument("--show", type=int, default=5)
    a = ap.parse_args()
    init_worker(a.chemilva)
    with ProcessPoolExecutor(max_workers=4, initializer=init_worker, initargs=(a.chemilva,)) as pool:
        single, un_single, cases = part_single(a, pool)
        ranges, un_ranges = part_ranges(a, pool)
        missing, un_missing = part_missing(a, pool, cases)
    invalid = part_invalid()
    results = {
        "go_clp": "v0.1.0",
        "rule_book": "clp",
        "seed": a.seed,
        "single": single,
        "ranges": ranges,
        "missing": missing,
        "invalid": invalid,
    }
    failures = []
    if single["results"] != single["cases"] * len(ENDPOINTS):
        failures.append("single: results do not add up to cases x endpoints")
    counted = (
        single["agree"] + single["subcategory_not_compared"] + sum(single["known_differences"].values())
        + single["unexplained_differences"] + single["undetermined"] + single["rejected"]
    )
    if counted != single["results"]:
        failures.append(f"single: {counted} counted of {single['results']}")
    if ranges["results"] != ranges["cases"] * len(ENDPOINTS):
        failures.append("ranges: results do not add up")
    if invalid["classified"]:
        failures.append(f"invalid: {invalid['classified']} inputs were classified")
    for title, items in (("single", un_single), ("ranges", un_ranges), ("missing", un_missing)):
        for line in items[: a.show]:
            print(f"DIFF {title}: {line}")
        if items:
            failures.append(f"{title}: {len(items)} unexplained")
    text = json.dumps(results, indent=2, sort_keys=True) + "\n"
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text)
    if a.check:
        with open(a.check) as f:
            if json.load(f) != results:
                failures.append(f"results differ from {a.check}")
    for f in failures:
        print("FAIL:", f, file=sys.stderr)
    return 2 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
