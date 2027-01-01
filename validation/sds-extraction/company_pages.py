#!/usr/bin/env python3
"""Score the composition table read from page images by mojifolia.

    company_pages.py <chemilva binary> <pdf directory> <work directory> <mojifolia binary> <manifest.toml>

The 20 pages of company_ocr.py. Unlike that script, the recognised words go
through `chemilva sds --extract` (with their positions and confidences), and
the rows of the resulting table are scored. Expected rows are those whose CAS
number is in the page's text layer; rows without a CAS number are left out. A
page that does not hold the section heading is given one and counted. The text
layer of the same page (`pdftotext -layout`) is scored beside it.
"""
import hashlib
import json
import re
import subprocess
import sys
import time
import unicodedata
from pathlib import Path

from company_ocr import CAS, PAGES
from evaluate import Tally, got, pair_up

HEADING = {"ja": "３．組成及び成分情報", "en": "3. Composition/information on ingredients"}


def run(command, data=None):
    return subprocess.run(command, input=data, capture_output=True, check=True,
                          timeout=600).stdout.decode("utf-8", "replace")


def recognise(binary, manifest, image, language):
    out = json.loads(run([binary, "recognize", str(image), "--models", manifest, "--lang",
                          "ja" if language == "ja" else "auto", "--format", "json"]))
    words = []
    for line in out["lines"]:
        if not line["text"].strip():
            continue
        xs = [p["x"] for p in line["quad"]]
        ys = [p["y"] for p in line["quad"]]
        score = line.get("score")
        words.append({"text": line["text"], "box": [min(xs), min(ys), max(xs), max(ys)],
                      "confidence": score["value"] if score else None})
    return words


def extract(chemilva, request):
    return json.loads(run([chemilva, "sds", "-", "--extract"], json.dumps(request).encode()))


def from_words(chemilva, words, language):
    result = extract(chemilva, {"pages": [{"words": words}]})
    if "no_composition_section" not in result["reasons"]:
        return result, False
    heading = {"text": HEADING[language], "box": [0, -100, 400, -80], "confidence": None}
    return extract(chemilva, {"pages": [{"words": [heading, *words]}]}), True


def from_text(chemilva, text, language):
    result = extract(chemilva, {"text": text})
    if "no_composition_section" not in result["reasons"]:
        return result, False
    return extract(chemilva, {"text": f"{HEADING[language]}\n{text}"}), True


def score(tally, truth, result):
    found = [got(c) for c in result["components"]]
    excluded = {e["component"] for e in result["draft"]["excluded"]}
    pairs, extra = pair_up(truth, [dict(f, drafted=n not in excluded) for n, f in enumerate(found)])
    for t, f in pairs:
        tally.add("rows_found", f is not None)
        if t.get("min") is None and t.get("max") is None:
            continue
        right = f is not None and (f["min"], f["max"]) == (t.get("min"), t.get("max"))
        tally.add("rows_with_right_bounds", right)
        if f is not None and f["drafted"]:
            tally.add("drafted_wrong_amount", not right)
    for f in found:
        tally.add("found_rows_expected", f["cas"] in {t["cas"] for t in truth})


def main(chemilva, pdfs, work, binary, manifest):
    documents = json.loads((Path(__file__).parent / "company.json").read_text())["documents"]
    documents = {d["id"]: d for d in documents}
    Path(work).mkdir(parents=True, exist_ok=True)
    tallies, headings, changed, seconds = {}, {"ocr": 0, "text": 0}, [], 0.0
    for name, page in PAGES.items():
        document = documents[name]
        language = document["language"]
        pdf = Path(pdfs) / f"{name}.pdf"
        if hashlib.sha256(pdf.read_bytes()).hexdigest() != document.get("sha256"):
            changed.append(name)
        image = Path(work) / name
        run(["pdftoppm", "-r", "200", "-png", "-f", str(page), "-l", str(page), "-singlefile",
             str(pdf), str(image)])
        text = run(["pdftotext", "-layout", "-f", str(page), "-l", str(page), str(pdf), "-"])
        there = set(CAS.findall(unicodedata.normalize("NFKC", text)))
        truth = [r for r in document["components"] if r["cas"] in there]
        start = time.time()
        words = recognise(binary, manifest, image.with_suffix(".png"), language)
        seconds += time.time() - start
        for source, (result, added) in (("ocr", from_words(chemilva, words, language)),
                                        ("text", from_text(chemilva, text, language))):
            headings[source] += added
            score(tallies.setdefault(f"{source}/{language}", Tally()), truth, result)
    print(json.dumps({"pages": len(PAGES), "manifest": Path(manifest).name,
                      "heading_added": headings, "pdfs_changed": changed,
                      "recognition_seconds": round(seconds), "figures": tallies}, indent=1))


if __name__ == "__main__":
    main(*sys.argv[1:])
