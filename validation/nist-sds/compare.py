#!/usr/bin/env python3
"""Compare chemilva-classify with the health classes stated in NIST SDSs.

    python3 compare.py extract SDS_DIR ANNEX_VI_SNAPSHOT.json > cases.json
    python3 compare.py run CHEMILVA_BINARY [--out results.json] [--check results.json]

`extract` reads the PDFs (needs `pdftotext`) and the snapshot written by
`import_international_regulatory.py eu-clp-annex6-pdf`. `run` needs only the
binary and cases.json, which holds the extracted values. The rules are in
README.md. No PDF and no text of an SDS is stored.
"""
import collections
import hashlib
import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).parent
CAS = re.compile(r"(?<![\d-])\d{2,7}-\d\d-\d(?![\d-])")
WATER = "7732-18-5"
NO_ADDITIVITY = {"7697-37-2", "7647-01-0", "7664-39-3", "7664-93-9", "7601-90-3",
                 "10035-10-6", "1310-73-2", "1310-58-3", "1336-21-6"}
# Entries Annex VI gives without this CAS number, or gives twice.
BY_INDEX = {
    "7697-37-2": "007-030-00-3",   # nitric acid, C <= 70 %
    "7647-01-0": "017-002-01-X",   # hydrochloric acid ... %, not the gas
    "7664-39-3": "009-003-00-1",   # hydrofluoric acid ... %, not the gas
    "106-97-8": "601-004-00-0",    # butane without butadiene
    "7439-92-1": "082-013-00-1",   # lead powder
    "13597-99-4": "004-002-00-2",  # beryllium compounds
    "18540-29-9": "024-017-00-8",  # chromium (VI) compounds
    "7778-39-4": "033-005-00-1",   # arsenic acid
    "7783-08-6": "034-002-00-8",   # selenium compounds
    "20328-96-5": "051-003-00-9",  # antimony compounds
    "10022-31-8": "056-002-00-7",  # barium salts
    "10045-94-0": "080-002-00-6",  # inorganic compounds of mercury
    "10102-45-1": "081-002-00-9",  # thallium compounds
    "10099-74-8": "082-001-00-6",  # lead compounds
    "1317-36-8": "082-001-00-6",
    "10102-06-4": "092-002-00-3",  # uranium compounds
}
ORAL, DERMAL = "acute_toxicity_oral", "acute_toxicity_dermal"
VAPOUR, DUST = "acute_toxicity_inhalation_vapour", "acute_toxicity_inhalation_dust_mist"
CLASSES = {
    "Skin Corr": "skin_corrosion_irritation", "Skin Irrit": "skin_corrosion_irritation",
    "Eye Dam": "serious_eye_damage_irritation", "Eye Irrit": "serious_eye_damage_irritation",
    "Resp Sens": "respiratory_sensitization", "Skin Sens": "skin_sensitization",
    "Muta": "germ_cell_mutagenicity", "Carc": "carcinogenicity", "Repr": "reproductive_toxicity",
    "STOT SE": "stot_single", "STOT RE": "stot_repeated", "Asp Tox": "aspiration_hazard",
}
INPUTS = [ORAL, DERMAL, VAPOUR, DUST] + sorted(set(CLASSES.values()))
COMPARED = [ORAL, DERMAL, "acute_toxicity_inhalation"] + sorted(set(CLASSES.values()))
ROUTE = {"H30": ORAL, "H31": DERMAL, "H33": "inhalation"}


# ---- extraction ---------------------------------------------------------------

LIMIT = re.compile(
    r"((?:Acute Tox|STOT SE|STOT RE|Skin Corr|Skin Irrit|Skin Sens|Eye Dam|Eye ?Irrit|Resp Sens|Muta|Carc|Repr|Asp Tox)\.? ?(\d[A-C]?))"
    r"[;,.]? ?H\d{3}[A-Za-z() ,]*[;:,]? ?"
    r"(?:C ?[≥>] ?(?P<ge>[\d,.]+) ?%|(?P<lo>[\d,.]+) ?% ?[≤<] ?C)"
)


def published_limits(raw):
    """Specific concentration limits of an Annex VI row, per endpoint.

    Only the lower bound matters: it is the concentration at or above which the
    ingredient gives that category. M-factors and ATEs are read elsewhere.
    """
    out = collections.defaultdict(list)
    for whole, cat, ge, lo in LIMIT.findall(" ".join(raw.split())):
        name = " ".join(whole[: whole.rindex(cat)].replace(".", " ").split())
        name = {"Eye Irrit": "Eye Irrit", "EyeIrrit": "Eye Irrit"}.get(name, name)
        ep = CLASSES.get(name)
        if ep is None or ep == "stot_single" and cat == "3":
            continue  # acute toxicity has no concentration limit; category 3 is not evaluated
        out[ep].append({"category": cat, "min": (ge or lo).replace(",", ".")})
    return {k: v for k, v in out.items()}


def annex_entry(entry, organic):
    """Classes, and which of them carry a specific limit, of an Annex VI entry."""
    codes = entry["codes"]
    raw = " ".join(codes["classification_raw"].split())
    limits = " ".join(codes["specific_limits_m_factors_ates_raw"].split())
    acute = iter(re.findall(r"H3(?:0[012]|1[012]|3[012])", codes["classification_h_codes_raw"]))
    out, ate = {}, {}
    pattern = r"(Acute Tox|Aquatic Acute|Aquatic Chronic|Flam|Ox|STOT SE|STOT RE|(?:Skin|Eye|Resp|Asp|Muta|Carc|Repr)\.?(?: ?(?:Corr|Irrit|Dam|Sens|Tox))?)\.?(?: (?:Gas|Liq\.|Sol\.))? ?(\d[A-Ca-c]?)"
    found = re.findall(pattern, raw)
    if len(found) != len(re.findall(r"(?<![\w.])\d[A-Ca-c]?(?![\w.])", raw)):
        raise ValueError(f"{entry['id']}: unread class in {raw!r}")
    for name, cat in found:
        name = " ".join(name.replace(".", " ").split())
        cat = cat.upper()
        if name == "Acute Tox":
            h = next(acute)
            assert {"1": "0", "2": "0", "3": "1", "4": "2"}[cat] == h[3], (entry["id"], raw)
            ep = ROUTE[h[:3]]
            if ep == "inhalation":
                vapour = organic or "vapours" in limits
                ep, other = (VAPOUR, DUST) if vapour else (DUST, VAPOUR)
                out[other] = "not classified"
                m = re.search(r"inhalation: ATE = ([\d ,.]+) ?mg/L", limits)
                if m:
                    ate["vapour" if vapour else "dust_mist"] = float(m[1].replace(" ", "").replace(",", "."))
        elif name in CLASSES:
            ep = CLASSES[name]
        else:
            continue  # physical and environmental hazards
        old = out.get(ep)
        if old in (None, "not classified") or cat < old[9:]:
            out[ep] = f"Category {cat}"
    published = published_limits(codes["specific_limits_m_factors_ates_raw"])
    return {"index": codes["index_number"], "classes": out, "ate": ate,
            "specific_limits": published, "specific_limits_for": sorted(published)}


def number_range(tail):
    """(min, max) in percent, or None when the SDS gives no number."""
    t = tail.replace("\uf0b3", "≥").replace("%", " ").replace(",", "").strip()
    if t.lower().startswith("balance"):
        return ["0", "100"]
    m = re.match(r"(\d+(?:\.\d+)?)\s*(?:to|–|-)\s*(\d+(?:\.\d+)?)\s*$", t)
    if m:
        return [m[1], m[2]]
    m = re.match(r"([<>≤≥]?)\s*(\d+(?:\.\d+)?)\s*$", t)
    if not m:
        return None
    return {"": [m[2], m[2]], "<": ["0", m[2]], "≤": ["0", m[2]], ">": [m[2], "100"], "≥": [m[2], "100"]}[m[1]]


def stated_classes(text):
    block = re.search(r"Health Hazards?:(.*?)Label Elements", text, re.S)
    if not block or not re.search(r"\n\s*Classification\b", text):
        return None
    got, last = {}, 0
    body = " ".join(block[1].split())
    for m in re.finditer(r"Category (\d[A-C]?)", body):
        name, last, cat = body[last:m.start()].lower(), m.end(), m[1]
        if "acute" in name:
            eps = [ep for word, ep in (("oral", ORAL), ("dermal", DERMAL), ("inhal", "acute_toxicity_inhalation")) if word in name]
        elif "single" in name:
            eps = ["stot_single"]
        elif "repeat" in name:
            eps = ["stot_repeated"]
        else:
            eps = [ep for word, ep in (("aspir", "aspiration_hazard"), ("carcin", "carcinogenicity"), ("germ", "germ_cell_mutagenicity"),
                   ("repro", "reproductive_toxicity"), ("skin sens", "skin_sensitization"), ("resp", "respiratory_sensitization"),
                   ("eye", "serious_eye_damage_irritation"), ("skin", "skin_corrosion_irritation")) if word in name][:1]
        if not eps:
            raise ValueError(f"unread class {name!r}")
        for ep in eps:
            got[ep] = cat
    return got


def viscosity(text):
    """Kinematic viscosity from section 9 when it is given with a density."""
    v = re.search(r"Viscosity[^\n:]*:?\s*([\d.]+)\s*(cSt|mm2/s|mPa|cP|centipoise)", text, re.I)
    d = re.search(r"(?:Specific Gravity|Relative Density|Density)[^\n:]*:\s*([\d.]+)", text, re.I)
    if not v:
        return None
    if v[2].lower() in ("cst", "mm2/s"):
        return float(v[1])
    return round(float(v[1]) / float(d[1]), 3) if d else None


def extract(folder, snapshot):
    data = json.load(open(snapshot))
    entries = data["entries"] if isinstance(data, dict) else data
    by_index = {e["codes"]["index_number"]: e for e in entries}
    by_cas = collections.defaultdict(list)
    for e in entries:
        for c in e["cas_numbers"]:
            by_cas[c].append(e)
    substances, cases, skipped = {}, [], collections.OrderedDict()

    def lookup(cas, name):
        if cas in substances:
            return
        if cas in BY_INDEX:
            found = [by_index[BY_INDEX[cas]]]
        else:
            found = by_cas.get(cas, [])
        assert len(found) < 2, (cas, [e["id"] for e in found])
        chapter = found and found[0]["codes"]["index_number"][:3]
        organic = bool(found) and (chapter >= "601" or cas in NO_ADDITIVITY)
        substances[cas] = {"name": name, **(annex_entry(found[0], organic) if found else {"index": None})}

    for path in sorted(pathlib.Path(folder).glob("*-MSDS.pdf")):
        number = path.name[: -len("-MSDS.pdf")]
        run = subprocess.run(["pdftotext", "-layout", path, "-"], capture_output=True, text=True)
        text = run.stdout
        stated = stated_classes(text)
        if stated is None or "COMPOSITION" not in text:
            skipped[number] = "no GHS health classification"
            continue
        if re.search(r"compressed gas|gas mixture|cylinder", text[:6000], re.I):
            skipped[number] = "gas"
            continue
        section = re.split(r"\n\s*4\. ", text.split("COMPOSITION", 1)[1])[0]
        rows = []
        for line in section.split("\n"):
            line = " ".join(line.split())
            m = CAS.search(line)
            if not m or re.search(r"Registry Number|CAS number", line):
                continue
            name = line[: m.start()].strip(" ,") or ("Water" if m[0] == WATER else "")
            tail = re.sub(r"^\s*(?:\d{3}-\d{3}-\d|\d{3}-\d{4}|not? (?:available|applicable|assigned))?\s*(?:\([a-z]\))?\s*", "", line[m.end():], flags=re.I)
            rows.append((name, m[0], number_range(tail)))
        if sum(r[2] is not None for r in rows) < 2:
            skipped[number] = "fewer than two components with a number"
            continue
        if len({r[1] for r in rows}) < len(rows):
            skipped[number] = "one SDS for several solutions"
            continue
        if sum(float(r[2][0]) for r in rows if r[2]) > 110:
            skipped[number] = "table also lists constituents of a component"
            continue
        for name, cas, _ in rows:
            lookup(cas, name)
        if not any(substances[cas]["index"] for _, cas, _ in rows):
            skipped[number] = "no component in Annex VI"
            continue
        cases.append({
            "srm": number,
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "components": [{"cas": cas, "percent": rng} for _, cas, rng in rows],
            "viscosity": viscosity(text),
            "stated": dict(sorted(stated.items())),
        })
    used = {c["cas"] for case in cases for c in case["components"]}
    return {
        "source": "https://tsapps.nist.gov/srmext/msds/<srm>-MSDS.pdf",
        "retrieved_on": "2026-12-31",
        "annex_vi": {"edition": entries[0]["codes"]["source_edition"],
                     "url": "https://webgate.ec.europa.eu/reqs2/public/v2/requirement/auxi/eu/32008R1272_chemkt_clp_annex_6.pdf"},
        "substances": {k: v for k, v in sorted(substances.items()) if k in used},
        "skipped": skipped,
        "cases": cases,
    }


# ---- comparison ---------------------------------------------------------------

def mixture(case, substances, strict, extra=None):
    """`extra`: CAS number -> {endpoint: class text}, a second source of ingredient
    classes. Annex VI wins where it lists the class; the second source fills what it
    leaves out, and only then does `as listed` assume "not classified"."""
    extra = extra or {}
    comps, low, high = [], 0.0, 0.0
    for c in case["components"]:
        s = substances[c["cas"]]
        lo, hi = c["percent"] or ["0", "100"]
        low, high = low + float(lo), high + float(hi)
        if c["cas"] == WATER:
            classes = {ep: "not classified" for ep in INPUTS}
        elif s["index"] is None:
            classes = dict(extra.get(c["cas"], {}))
        else:
            classes = dict(extra.get(c["cas"], {}))
            if not strict:
                classes = {**{ep: "not classified" for ep in INPUTS}, **classes}
            classes.update(s["classes"])
        comp = {"id": c["cas"], "basis": "mass_percent", "concentration": {"min": lo, "max": hi}, "classifications": classes}
        if s.get("ate"):
            comp["ate"] = s["ate"]
        if s.get("specific_limits"):
            comp["specific_limits"] = s["specific_limits"]
        if c["cas"] in NO_ADDITIVITY:
            comp["additivity_not_applicable"] = True
        comps.append(comp)
    doc = {"id": case["srm"], "complete": high >= 100, "state": "solid_or_liquid", "components": comps}
    if case["viscosity"] is not None:
        doc["kinematic_viscosity_40c"] = case["viscosity"]
    return doc


def severity(category):
    return 0 if category is None else 10 - int(category[0])


GENERIC = {  # lowest generic limit (percent) that lets an ingredient of this
    # category reach the mixture, as the engine applies it
    ("skin_corrosion_irritation", "1"): 5.0, ("skin_corrosion_irritation", "2"): 10.0,
    ("serious_eye_damage_irritation", "1"): 3.0, ("serious_eye_damage_irritation", "2"): 10.0,
    ("respiratory_sensitization", "1"): 0.1, ("skin_sensitization", "1"): 0.1,
    ("germ_cell_mutagenicity", "1"): 0.1, ("germ_cell_mutagenicity", "2"): 1.0,
    ("carcinogenicity", "1"): 0.1, ("carcinogenicity", "2"): 1.0,
    ("reproductive_toxicity", "1"): 0.3, ("reproductive_toxicity", "2"): 3.0,
    ("stot_single", "1"): 1.0, ("stot_single", "2"): 1.0,
    ("stot_repeated", "1"): 1.0, ("stot_repeated", "2"): 10.0,
    ("aspiration_hazard", "1"): 10.0,
}
SEVERE = {  # limit (percent) above which a category 1 ingredient makes the
    # mixture category 1 rather than the next category down
    "skin_corrosion_irritation": 5.0, "serious_eye_damage_irritation": 3.0,
    "stot_single": 10.0, "stot_repeated": 10.0,
}


def sources(case, substances, ep, extra=None):
    """Components whose Annex VI entry (or second source) carries this class:
    (cas, category, max %, specific limit?)."""
    out = []
    for c in case["components"]:
        s = substances[c["cas"]]
        for key, cat in {**(extra or {}).get(c["cas"], {}), **s.get("classes", {})}.items():
            if (key.startswith(ep) or (ep == "acute_toxicity_inhalation" and "inhalation" in key)) and cat != "not classified":
                out.append((c["cas"], cat[9:], float((c["percent"] or ["0", "100"])[1]), ep in s.get("specific_limits_for", []) or (ep == "serious_eye_damage_irritation" and "skin_corrosion_irritation" in s.get("specific_limits_for", []))))
    return out


def explain(case, substances, ep, mine, theirs, strict, unknown_share, extra=None):
    """A reason computed from the input, or None. Never from the result alone."""
    found = sources(case, substances, ep, extra)
    no_entry = [c["cas"] for c in case["components"]
                if substances[c["cas"]]["index"] is None and c["cas"] not in (extra or {})]
    if severity(mine) < severity(theirs):
        if not found:
            return "class not stated for any ingredient, an ingredient has no entry" if strict and no_entry else "class not stated for any ingredient"
        below = [f for f in found if f[2] < GENERIC.get((ep, f[1][0]), 0.0)]
        if below and len(below) == len(found):
            return "specific limit not applied" if any(f[3] for f in below) else "below the generic limit"
        severe = [f for f in found if f[1][0] == (theirs or " ")[0]]
        if severe and all(f[2] < SEVERE.get(ep, 0.0) for f in severe):
            return "below the limit for the more severe category"
        if ep.startswith("acute_toxicity") and mine is None:
            return "the additivity formula reaches no category at these concentrations"
        if ep.startswith("acute_toxicity") and strict and unknown_share > 10:
            return "unknown share removed from the numerator"
        if strict and no_entry:
            return "an ingredient has no entry"
        return None
    if severity(mine) > severity(theirs):
        if ep.startswith("acute_toxicity"):
            if strict and unknown_share > 10:
                return "unknown share removed from the numerator"
            return "acute toxicity from the categories of the ingredients"
        if found:
            return "ingredient class reaches the generic limit"
        return None
    return None


RELEVANT = {}  # endpoint -> lowest generic limit (percent) at which an ingredient can matter
for (_ep, _cat), _v in GENERIC.items():
    RELEVANT[_ep] = min(RELEVANT.get(_ep, 1.0), _v, 1.0)


RANGES = "the stated concentration ranges reach different results"


def held_cause(case, data, doc, endpoint, verdict, has_entry):
    """Why the result is held, decided from the input and the engine's own reason."""
    reason = verdict.get("reason", "unknown_components")  # no outcome at all: no ingredient states the route
    if reason == "straddles":
        return "the stated concentration ranges reach different results"
    if reason == "unsupported_input":
        return "category not evaluated (STOT single category 3)"
    if reason == "missing_input":
        return ("kinematic viscosity not stated in the SDS" if endpoint == "aspiration_hazard"
                else "an input the rule needs is missing")
    # unknown_components: the ingredients of at least the relevant share that state no class
    relevant = RELEVANT.get(endpoint.split("_inhalation")[0], 1.0)
    unknown = [c for c in doc["components"]
               if float(c["concentration"]["max"]) >= relevant and endpoint not in c["classifications"]]
    if any(not has_entry(c["id"]) for c in unknown):
        return "an ingredient has no entry in any source"
    if unknown:
        return "an ingredient has an entry but the source states no class for this endpoint"
    if not doc["complete"]:
        return "the listed ingredients do not add up to 100 %"
    return "other"


# Where a difference comes from. No reason is a "rule" difference: the SDS states eye
# 2A/2B, which CLP lacks, but that only becomes a difference when the classifier
# finds no eye class at all, and the reason is then the missing class.
# `ingredient_data`: it rests on the class or limit an ingredient is given
# (EU harmonised class or specific limit, or the NITE class), which the SDS may not share. `sds_judgement`: the SDS rests on something the
# classifier is not given (test data, bridging, expert judgement).
ORIGIN = {
    "class not stated for any ingredient": "ingredient_data",
    "class not stated for any ingredient, an ingredient has no entry": "ingredient_data",
    "ingredient class reaches the generic limit": "ingredient_data",
    "acute toxicity from the categories of the ingredients": "ingredient_data",
    "unknown share removed from the numerator": "unsettled",
    "below the generic limit": "sds_judgement",
    "below the limit for the more severe category": "sds_judgement",
    "the additivity formula reaches no category at these concentrations": "sds_judgement",
    "specific limit not applied": "unsettled",
    "an ingredient has no entry": "unsettled",
}


def compare(binary, data, strict, extra=None, nite_cas=None):
    rows = []
    for case in data["cases"]:
        doc = mixture(case, data["substances"], strict, extra)
        has_entry = lambda cas: data["substances"][cas]["index"] is not None or cas in (nite_cas or ())
        share = 100.0 - sum(float(c["concentration"]["min"]) for c in doc["components"]
                            if c["classifications"] or c["cas" if False else "id"] == WATER)
        r = subprocess.run([binary, "classify", "-", "--explain"], input=json.dumps(doc), capture_output=True, text=True)
        if r.returncode:
            rows.append({"srm": case["srm"], "endpoint": "*", "result": "refused", "sds": None,
                         "reason": "concentrations add up to more than 100 %", "detail": r.stderr.strip()[:200]})
            continue
        got = {o["endpoint"]: o for o in json.loads(r.stdout)["outcomes"]}
        for ep in COMPARED:
            # No outcome is given for a route no ingredient has data for.
            none = {"verdict": {"state": "undetermined"}, "contributions": []}
            outs = [got.get(k, none) for k in ((VAPOUR, DUST) if ep == "acute_toxicity_inhalation" else (ep,))]
            states = [o["verdict"]["state"] for o in outs]
            cats = [o["verdict"].get("category") for o in outs if o["verdict"]["state"] == "classified"]
            mine = max(cats, key=severity) if cats else None
            theirs = case["stated"].get(ep)
            if ep == "stot_single" and theirs == "3":
                theirs = None  # category 3 is not derived by the engine
            if mine is None and "undetermined" in states:
                held = outs[states.index("undetermined")]
                key = (VAPOUR, DUST)[states.index("undetermined")] if ep == "acute_toxicity_inhalation" else ep
                result = "held"
                reason = held_cause(case, data, doc, key, held["verdict"], has_entry)
                resolution = held.get("resolution") or {}
                settles = [p["component_id"] for p in resolution.get("pivotal", [])]
            elif severity(mine) == severity(theirs):
                result, reason = "same", None
            else:
                result = "more severe" if severity(mine) > severity(theirs) else "less severe"
                reason = explain(case, data["substances"], ep, mine, theirs, strict, share, extra)
            rows.append({"srm": case["srm"], "endpoint": ep, "result": result, "chemilva": mine, "sds": theirs,
                         "settled_by": settles if result == "held" and reason == RANGES else None,
                         "resolution": resolution if result == "held" and reason == RANGES else None,
                         "reason": reason, "origin": ORIGIN.get(reason) if result != "same" and result != "held" else None,
                         "counted": sorted({c["component_id"] for o in outs for c in o["contributions"]})})
    return rows


def rate(num, den):
    return round(100.0 * num / den, 1) if den else None


def stats(rows):
    """Counts of one comparison. Every row lands in exactly one result."""
    named = [r for r in rows if r["sds"]]
    diff = collections.Counter()
    for r in rows:
        if r["result"] in ("more severe", "less severe", "refused"):
            diff[f'{r["result"]}: {r["reason"] or "UNEXPLAINED"}'] += 1
    out = {
        "compared": len(rows),
        "results": dict(sorted(collections.Counter(r["result"] for r in rows).items())),
        "classes_the_sds_names": dict(sorted(collections.Counter(r["result"] for r in named).items())),
        "differences": dict(sorted(diff.items())),
        "unexplained": sorted((r["srm"], r["endpoint"], r["chemilva"], r["sds"]) for r in rows
                              if r["result"] in ("more severe", "less severe") and not r["reason"]),
    }
    for label, part in (("all", rows), ("sds_names_the_class", named)):
        counts = collections.Counter(r["result"] for r in part)
        decided = counts["same"] + counts["more severe"] + counts["less severe"]
        asked = len(part) - counts["refused"]
        origin = collections.Counter(r["origin"] or "none" for r in part if r["result"] in ("more severe", "less severe"))
        out.setdefault("determined", {})[label] = {
            "decided": decided, "asked": asked,
            "decided_percent": rate(decided, asked),
            "same_when_decided_percent": rate(counts["same"], decided),
            "differences_by_origin": dict(sorted(origin.items())),
        }
        out.setdefault("held_causes", {})[label] = dict(sorted(collections.Counter(
            r["reason"] for r in part if r["result"] == "held").items()))
        assert sum(out["held_causes"][label].values()) == counts["held"]
    return out


def range_holds(rows):
    """Results held because the ranges reach different results: what
    `chemilva classify --explain` says would settle them, by status."""
    out = {}
    for label, part in (("all", rows), ("sds_names_the_class", [r for r in rows if r["sds"]])):
        held = [r for r in part if r["result"] == "held" and r.get("settled_by") is not None]
        found = [r["resolution"] for r in held]
        status = collections.Counter(f.get("status", "none") for f in found)
        one = [r for r in held if r["settled_by"]]
        groups = [f for f in found if f.get("status") == "several_ingredients"]
        proven = [f for f in groups if any(g["proven"] for g in f["sets"])]
        whole = len(one) + len(groups)
        partly = status["partly"]
        out[label] = {
            "held_by_ranges": len(held),
            "status": dict(sorted(status.items())),
            "settled_by_one_ingredient": len(one),
            "settled_by_a_group_proven": len(proven),
            "settled_by_a_group_sampled_only": len(groups) - len(proven),
            "settled_in_part_of_a_range_only": partly,
            "search_limit_reached": sum(bool(f.get("limit_reached")) for f in found),
            "whole_range_percent": rate(whole, len(held)),
            "whole_or_part_percent": rate(whole + partly, len(held)),
            "ingredients_that_settle": dict(sorted(collections.Counter(len(r["settled_by"]) for r in one).items())),
        }
    return out


def summary(data, binary):
    out = {"cases": len(data["cases"]), "skipped": collections.Counter(data["skipped"].values()), "modes": {}}
    for mode in ("strict", "as_listed"):
        rows = compare(binary, data, mode == "strict")
        out["modes"][mode] = stats(rows)
        out["modes"][mode]["range_holds"] = range_holds(rows)
    return out


# ---- a second source of ingredient classes: the NITE integrated GHS results --------

NITE_KEYS = {
    "急性毒性（経口）": ORAL, "急性毒性（経皮）": DERMAL, "急性毒性（吸入：蒸気）": VAPOUR,
    "急性毒性（吸入：粉塵、ミスト）": DUST, "皮膚腐食性／刺激性": "skin_corrosion_irritation",
    "眼に対する重篤な損傷性／眼刺激性": "serious_eye_damage_irritation", "呼吸器感作性": "respiratory_sensitization",
    "皮膚感作性": "skin_sensitization", "生殖細胞変異原性": "germ_cell_mutagenicity", "発がん性": "carcinogenicity",
    "生殖毒性": "reproductive_toxicity", "特定標的臓器毒性（単回暴露）": "stot_single",
    "特定標的臓器毒性（反復暴露）": "stot_repeated", "誤えん有害性": "aspiration_hazard",
}
# Categories the CLP and JIS rule books evaluate; a class outside them is "not classified" here.
EVALUATED = {ORAL: "1234", DERMAL: "1234", VAPOUR: "1234", DUST: "1234", "aspiration_hazard": "1",
             "skin_corrosion_irritation": "1 1A 1B 1C 2".split(), "stot_single": "123", "stot_repeated": "12"}


def nite_classes(workbook, wanted):
    """CAS number -> {endpoint: class text} for the CAS numbers in `wanted`.

    The workbook is read from a local file and nothing from it is stored. A CAS
    number with two records that disagree is dropped (counted, not guessed).
    """
    import openpyxl
    sys.path.insert(0, str(HERE.parents[1]))
    from scripts.generators.import_ghs_nite import ENDPOINTS, normalize

    sheet = openpyxl.load_workbook(workbook, read_only=True, data_only=True).active
    rows = iter(sheet.values)
    header = next(rows)
    assert list(header[4:39]) == ENDPOINTS, "NITE workbook layout changed"
    found, conflicts, records = {}, set(), 0
    for row in rows:
        records += 1
        for cas in set(CAS.findall(row[0] or "")) & wanted:
            got = {}
            for name, value in zip(ENDPOINTS, row[4:39]):
                key = NITE_KEYS.get(" ".join(name.split()))
                if key is None:
                    continue
                state, cats = normalize("" if value is None else str(value))
                if state == "classified":
                    allowed = EVALUATED.get(key)
                    cats = [c for c in cats if allowed is None or c in allowed]
                    got[key] = f"Category {min(cats, key=lambda c: (c[0], c[1:] != '', c))}" if cats else "not classified"
                elif state == "not_classified":
                    got[key] = "not classified"
                elif state == "out_of_scope":
                    got[key] = "分類対象外"
                # insufficient_data, not_provided and unrecognised stay unknown
            if cas in found and found[cas] != got:
                conflicts.add(cas)
            found[cas] = got
    for cas in conflicts:
        found.pop(cas, None)
    return found, {"records_read": records, "conflicting_cas_numbers": len(conflicts)}


def with_nite(data, binary, workbook, retrieved_on):
    import hashlib
    wanted = set(data["substances"])
    extra, meta = nite_classes(workbook, wanted)
    out = {
        "source": {"name": "NITE integrated GHS classification results",
                   "url": "https://www.chem-info.nite.go.jp/chem/ghs/files/list_nite_all.xlsx",
                   "retrieved_on": retrieved_on,
                   "sha256": hashlib.sha256(pathlib.Path(workbook).read_bytes()).hexdigest(),
                   **meta,
                   "ingredients": len(wanted) - 1,  # water is not looked up
                   "ingredients_with_a_record": len(extra),
                   "ingredients_without_annex_vi_entry": sum(1 for v in data["substances"].values() if v["index"] is None),
                   "of_those_with_a_record": sum(1 for c in extra if data["substances"][c]["index"] is None)},
        "modes": {},
    }
    kept = {}
    for name, strict, source in (("strict", True, None), ("strict_with_nite", True, extra),
                                 ("as_listed", False, None), ("as_listed_with_nite", False, extra)):
        rows = compare(binary, data, strict, source, set(extra))
        kept[name] = {(r["srm"], r["endpoint"]): r for r in rows}
        out["modes"][name] = stats(rows)
    for base in ("strict", "as_listed"):
        before, after = kept[base], kept[base + "_with_nite"]
        moves = collections.Counter(f'{before[k]["result"]} -> {after[k]["result"]}'
                                    for k in before if before[k]["result"] != after[k]["result"])
        out.setdefault("changes", {})[base] = dict(sorted(moves.items()))
        out.setdefault("newly_less_severe", {})[base] = sorted(
            [k[0], k[1], after[k]["sds"], after[k]["chemilva"], after[k]["reason"]]
            for k in before if after[k]["result"] == "less severe" and before[k]["result"] != "less severe")
        by_case = {c["srm"]: c for c in data["cases"]}
        for item in out["newly_less_severe"][base]:
            item.append([f'{data["substances"][cas]["name"]} {cat} ({mx:g} %)'
                         for cas, cat, mx, _ in sources(by_case[item[0]], data["substances"], item[1], extra)])
    return out


def report(data, binary, path):
    """One line per difference where the SDS names the class, with the ingredients
    that carry it, for reading by a person (validation/nist-sds/differences.md)."""
    lines = ["# Differences where the SDS names the class", "",
             "Generated by `compare.py run ... --report`; the reading of each is in `less-severe.md`.", ""]
    for mode in ("strict", "as_listed"):
        rows = [r for r in compare(binary, data, mode == "strict")
                if r["sds"] and r["result"] in ("more severe", "less severe")]
        lines += [f"## {mode}: {len(rows)} differences", "",
                  "| SRM | Class | SDS | chemilva | Result | Ingredients carrying the class (max %) | Reason | Origin |",
                  "|---|---|---|---|---|---|---|---|"]
        cases = {c["srm"]: c for c in data["cases"]}
        for r in sorted(rows, key=lambda r: (r["result"], r["srm"], r["endpoint"])):
            found = sources(cases[r["srm"]], data["substances"], r["endpoint"])
            carriers = ", ".join(f'{data["substances"][cas]["name"]} {cat} ({mx:g})' for cas, cat, mx, _ in found) or "none"
            lines.append(f'| {r["srm"]} | {r["endpoint"]} | {r["sds"]} | {r["chemilva"]} | {r["result"]} | {carriers} | {r["reason"]} | {r["origin"]} |')
        lines.append("")
    pathlib.Path(path).write_text("\n".join(lines) + "\n")


def main():
    if sys.argv[1] == "extract":
        json.dump(extract(sys.argv[2], sys.argv[3]), sys.stdout, ensure_ascii=False, indent=1)
        print()
        return 0
    data = json.load(open(HERE / "cases.json"))
    args = sys.argv[3:]
    if "--nite" in args:
        text = json.dumps(with_nite(data, sys.argv[2], args[args.index("--nite") + 1], args[args.index("--retrieved-on") + 1]), indent=1)
        print(text)
        if "--out-nite" in args:
            pathlib.Path(args[args.index("--out-nite") + 1]).write_text(text + "\n")
        if "--check-nite" in args:
            want = json.loads(pathlib.Path(args[args.index("--check-nite") + 1]).read_text())
            if want != json.loads(text):
                print("results differ from the stored file", file=sys.stderr)
                return 1
        return 0
    got = summary(data, sys.argv[2])
    text = json.dumps(got, indent=1, sort_keys=False)
    print(text)
    for mode, result in got["modes"].items():
        if result["unexplained"]:
            print(f"{mode}: {len(result['unexplained'])} differences without a reason", file=sys.stderr)
            return 1
    if "--report" in args:
        report(data, sys.argv[2], args[args.index("--report") + 1])
    if "--out" in args:
        pathlib.Path(args[args.index("--out") + 1]).write_text(text + "\n")
    if "--check" in args:
        want = json.loads(pathlib.Path(args[args.index("--check") + 1]).read_text())
        if want != json.loads(text):
            print("results differ from the stored file", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
