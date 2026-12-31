#!/usr/bin/env python3
"""Prepare and read the NITE-Gmiccs comparison sheet.

    sheet.py make CHEMILVA_BINARY > sheet.csv     # one row per case, Gmiccs column empty
    sheet.py compare sheet.csv                    # after the column was filled by hand

The inputs are the hand-derived cases of validation/jis-mixtures/cases.json. Enter
each mixture in NITE-Gmiccs yourself and write the category it returns in
`gmiccs_result` ("1", "1A", "2", "none"; leave empty if it gave no result).
The results of NITE-Gmiccs are NITE's: this repository does not store them, and
the filled sheet must not be committed without NITE's permission
(https://www.nite.go.jp/homepage/policy.html).
"""
import csv
import json
import pathlib
import subprocess
import sys

CASES = pathlib.Path(__file__).resolve().parents[3] / "validation/jis-mixtures/cases.json"
COLUMNS = ["id", "endpoint", "ingredients", "table_expected", "chemilva", "gmiccs_result"]


def label(c):
    return "none" if c is None else c


def chemilva_result(binary, case):
    r = subprocess.run([binary, "classify", "--rule-book", "jis", "-"], input=json.dumps(case["mixture"]),
                       capture_output=True, text=True, check=True)
    v = next(o for o in json.loads(r.stdout)["outcomes"] if o["endpoint"] == case["endpoint"])["verdict"]
    if v["state"] == "classified":
        return v["category"]
    return "none" if v["state"] == "not_classified" else "undetermined"


def make(binary):
    w = csv.DictWriter(sys.stdout, COLUMNS, lineterminator="\n")
    w.writeheader()
    for c in json.load(open(CASES))["cases"]:
        ings = "; ".join(
            f"{x['id']} {x['concentration']['min']}%"
            + (f" {c['endpoint']}={x['classifications'][c['endpoint']]}" if c["endpoint"] in x["classifications"] else "")
            + (f" ATE(oral)={x['ate']['oral']}" if "ate" in x else "")
            for x in c["mixture"]["components"]
        )
        w.writerow({"id": c["id"], "endpoint": c["endpoint"], "ingredients": ings,
                    "table_expected": label(c["expected"]), "chemilva": chemilva_result(binary, c), "gmiccs_result": ""})


def compare(path):
    rows = list(csv.DictReader(open(path)))
    entered = [r for r in rows if r["gmiccs_result"].strip()]
    agree = [r for r in entered if r["gmiccs_result"].strip() == r["chemilva"]]
    print(f"{len(rows)} cases, {len(entered)} entered, {len(agree)} agree with chemilva")
    for r in entered:
        if r not in agree:
            print(f"DIFF {r['id']}: Gmiccs={r['gmiccs_result']} chemilva={r['chemilva']} table={r['table_expected']}")
    return 0 if len(agree) == len(entered) else 2


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "make":
        make(sys.argv[2])
    elif len(sys.argv) == 3 and sys.argv[1] == "compare":
        sys.exit(compare(sys.argv[2]))
    else:
        sys.exit(__doc__)
