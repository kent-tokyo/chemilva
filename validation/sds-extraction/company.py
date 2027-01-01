#!/usr/bin/env python3
"""Measure the readers on SDS PDFs that companies publish. See README.md.

    company.py fetch <pdf directory>
    company.py score <chemilva binary> <pdf directory> [<studio reader bundle>]

Add `--list company-holdout.json` before the command for the second set.

company.json lists the documents and the values read from their page images
before any reader was run. The PDFs are not kept in this repository.
"""
import hashlib
import json
import subprocess
import sys
import urllib.request
from pathlib import Path

from evaluate import Tally, extract, got, number
from evaluate import pair_up as pair_by_cas

HERE = Path(__file__).resolve().parent
LIST = "company.json"


def documents():
    return json.loads((HERE / LIST).read_text())["documents"]


def fetch(directory):
    Path(directory).mkdir(parents=True, exist_ok=True)
    for doc in documents():
        path = Path(directory) / f"{doc['id']}.pdf"
        if path.exists():
            continue
        try:
            request = urllib.request.Request(doc["url"], headers={"User-Agent": "Mozilla/5.0"})
            with urllib.request.urlopen(request, timeout=60) as answer:
                data = answer.read()
        except OSError as error:
            print(f"{doc['id']}\tfailed\t{error}")
            continue
        if not data.startswith(b"%PDF"):
            print(f"{doc['id']}\tnot a PDF")
            continue
        path.write_bytes(data)
        print(f"{doc['id']}\tok\t{hashlib.sha256(data).hexdigest()}")


def pair_up(truth, found):
    """By CAS number; a row without one takes a found row without one, preferring equal bounds."""
    pairs, left = pair_by_cas([t for t in truth if t["cas"]], found)
    # Optional rows come last, so that they never take a required row's answer.
    for t in sorted((t for t in truth if not t["cas"]), key=lambda t: bool(t.get("optional"))):
        open_rows = [f for f in left if f["cas"] is None]
        same = [f for f in open_rows if (f["min"], f["max"]) == (t["min"], t["max"])]
        match = (same or open_rows or [None])[0]
        if match is not None:
            left.remove(match)
        pairs.append((t, match))
    return pairs, left


def score(found, truth, fields, tally):
    """Returns the names of what differs."""
    pairs, extra = pair_up(truth, found)
    differs = ["extra_row"] * len(extra)
    for t, f in pairs:
        if t.get("optional"):
            continue
        tally.add("rows_recall", f is not None)
        if f is None:
            differs.append("missing_row")
            continue
        for field in fields:
            if field in t:
                ok = f[field] == t[field]
                tally.add(field, ok)
                if not ok:
                    differs.append(field)
        if t.get("state") in ("withheld", "not_stated", "balance", "ambiguous"):
            filled = f["min"] is not None or f["max"] is not None
            tally.add("unstated_not_filled", not filled)
            if filled:
                differs.append("filled")
    for f in found:
        tally.add("rows_precision", f not in extra)
    return differs


def engine(binary, pdf):
    text = subprocess.run(["pdftotext", "-layout", str(pdf), "-"], capture_output=True,
                          timeout=60, check=True).stdout.decode("utf-8", "replace")
    result = extract(binary, text)
    found = [got(c) for c in result["components"]]
    for f in found:
        if f["inclusive"] is not None:
            f["inclusive"] = list(f["inclusive"])
    return found, result["status"], len(result["unread"]), bool(text.strip())


def studio(bundle, pdf):
    done = subprocess.run(["node", bundle, str(pdf)], capture_output=True, timeout=120, check=True)
    out = json.loads(done.stdout)
    found = [{"name": c["name"], "cas": c["cas"] or None, "min": number(c["min"] or None),
              "max": number(c["max"] or None), "unsure": c["unsure"]} for c in out["components"]]
    return found, out["lines"]


def main(binary, directory, bundle=None):
    tallies, rows = {}, []
    for doc in documents():
        pdf = Path(directory) / f"{doc['id']}.pdf"
        row = {"id": doc["id"], "language": doc["language"]}
        rows.append(row)
        if not pdf.exists() or "components" not in doc:
            row["skipped"] = doc.get("skipped", "not fetched")
            continue
        row["sha256_matches"] = hashlib.sha256(pdf.read_bytes()).hexdigest() == doc.get("sha256")
        truth = doc["components"]

        tally = tallies.setdefault(f"engine/{doc['language']}", Tally())
        found, status, unread, has_text = engine(binary, pdf)
        differs = score(found, truth, ["cas", "min", "max", "inclusive"], tally)
        tally.add("false_complete", status == "complete" and bool(differs))
        pairs, _ = pair_up(truth, found)
        for t, f in pairs:
            if f and f["state"] == "stated":
                wrong_amount = (f["min"], f["max"]) != (t.get("min"), t.get("max"))
                tally.add("stated_wrong_amount", wrong_amount)
        tally.add("no_rows_found", bool(truth) and not found)
        row["engine"] = {"status": status, "rows": len(found), "unread": unread,
                         "has_text": has_text, "differs": sorted(set(differs))}

        if bundle:
            tally = tallies.setdefault(f"studio/{doc['language']}", Tally())
            found, lines = studio(bundle, pdf)
            differs = score(found, truth, ["cas", "min", "max"], tally)
            # A wrong value that no one is asked to look at.
            pairs, _ = pair_up(truth, found)
            for t, f in pairs:
                if f and not f["unsure"] and (f["min"] is not None or f["max"] is not None):
                    tally.add("silent_wrong_amount", (f["min"], f["max"]) != (t.get("min"), t.get("max")))
            tally.add("no_rows_found", bool(truth) and not found)
            row["studio"] = {"rows": len(found), "lines": lines, "differs": sorted(set(differs))}
    return {"documents": len(rows), "figures": tallies, "rows": rows}


if __name__ == "__main__":
    args = sys.argv[1:]
    if args[0] == "--list":
        LIST, args = args[1], args[2:]
    mode, *rest = args
    if mode == "fetch":
        fetch(*rest)
    else:
        print(json.dumps(main(*rest), ensure_ascii=False, indent=1))
