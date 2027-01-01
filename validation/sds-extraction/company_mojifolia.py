#!/usr/bin/env python3
"""Score mojifolia on the page images that company_ocr.py rendered.

    company_mojifolia.py <pdf directory> <image directory> <mojifolia binary> <manifest.toml>

Same pages, rows and scoring as company_ocr.py.
"""
import json
import re
import sys
import time
import unicodedata
from pathlib import Path

from company_ocr import CAS, PAGES, lines, run, score


def mojifolia(image, binary, manifest, language):
    out = run([binary, "recognize", str(image), "--models", manifest, "--lang",
               "ja" if language == "ja" else "auto", "--format", "json"])
    words = []
    for line in json.loads(out)["lines"]:
        xs = [p["x"] for p in line["quad"]]
        ys = [p["y"] for p in line["quad"]]
        words.append((min(xs), (min(ys) + max(ys)) / 2, max(ys) - min(ys), line["text"]))
    return lines(words)


def main(pdfs, images, binary, manifest):
    documents = json.loads((Path(__file__).parent / "company.json").read_text())["documents"]
    documents = {d["id"]: d for d in documents}
    for name, page in PAGES.items():
        document = documents[name]
        text = run(["pdftotext", "-layout", "-f", str(page), "-l", str(page), f"{pdfs}/{name}.pdf", "-"])
        there = set(CAS.findall(unicodedata.normalize("NFKC", text)))
        rows = [r for r in document["components"] if r["cas"] in there]
        start = time.time()
        found = mojifolia(Path(images) / f"{name}.png", binary, manifest, document["language"])
        result = score(found, rows) + [round(time.time() - start, 1)]
        (Path(images) / f"{name}.mojifolia-{Path(manifest).stem}.txt").write_text("\n".join(found))
        print(json.dumps({"id": name, "language": document["language"], "mojifolia": result}), flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
