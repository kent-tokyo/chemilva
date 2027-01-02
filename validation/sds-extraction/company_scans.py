#!/usr/bin/env python3
"""Score `chemilva mhlw extract-text` on scans.

    company_scans.py <chemilva binary> <pdf directory> <work directory> [dpi]

Needs Pillow, and poppler on PATH to make the scans; `chemilva` runs
without it. The 20 pages of company_ocr.py are made into PDFs that hold only an
image (default 200 dpi), so the whole path from a scanned PDF to text is measured.
Rows are scored as in company_ocr.py: the CAS number, and its bounds on the same
line.
"""
import json
import subprocess
import sys
import time
import unicodedata
from pathlib import Path

from PIL import Image

from company_ocr import CAS, PAGES, run, score


def main(chemilva, pdfs, work, dpi="200"):
    documents = json.loads((Path(__file__).parent / "company.json").read_text())["documents"]
    documents = {d["id"]: d for d in documents}
    totals = {language: [0, 0, 0, 0, 0.0] for language in ("ja", "en")}
    for name, page in PAGES.items():
        source, image, only = f"{pdfs}/{name}.pdf", Path(work) / f"{name}-{dpi}", Path(work) / f"{name}-{dpi}.pdf"
        which = ["-f", str(page), "-l", str(page)]
        run(["pdftoppm", "-r", dpi, "-png", *which, "-singlefile", source, str(image)])
        Image.open(f"{image}.png").convert("RGB").save(only, resolution=float(dpi), quality=90)
        text = run(["pdftotext", "-layout", *which, source, "-"])
        there = set(CAS.findall(unicodedata.normalize("NFKC", text)))
        rows = [r for r in documents[name]["components"] if r["cas"] in there]
        language = "ja" if documents[name]["language"] == "ja" else "en"
        start = time.time()
        out = subprocess.run([chemilva, "mhlw", "extract-text", "--input", str(only)],
                             capture_output=True, check=True, timeout=600).stdout.decode()
        result = score(out.splitlines(), rows) + [time.time() - start]
        Path(f"{image}.txt").write_text(out)
        totals[language] = [a + b for a, b in zip(totals[language], result)]
        print(name, result, file=sys.stderr, flush=True)
    for language, (cas, of, amounts, with_amount, seconds) in totals.items():
        print(json.dumps({"language": language, "cas": f"{cas}/{of}",
                          "amounts": f"{amounts}/{with_amount}", "seconds": round(seconds, 1)}))


if __name__ == "__main__":
    main(*sys.argv[1:])
