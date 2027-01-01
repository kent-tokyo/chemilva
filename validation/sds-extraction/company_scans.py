#!/usr/bin/env python3
"""Score `chemilva mhlw extract-text` on scans, with mojifolia and with Tesseract.

    company_scans.py <chemilva binary> <pdf directory> <work directory> <manifest.toml> [dpi]

Needs Pillow, and `mojifolia`, `tesseract` and poppler on PATH. The 20 pages of
company_ocr.py are made into PDFs that hold only an image (default 200 dpi), so
the whole path from a scanned PDF to text is measured. Rows are scored as in
company_ocr.py: the CAS number, and its bounds on the same line.
"""
import json
import os
import subprocess
import sys
import time
import unicodedata
from pathlib import Path

from PIL import Image

from company_ocr import CAS, PAGES, run, score

VARIABLE = "CHEMILVA_MOJIFOLIA_MODELS"


def main(chemilva, pdfs, work, manifest, dpi="200"):
    documents = json.loads((Path(__file__).parent / "company.json").read_text())["documents"]
    documents = {d["id"]: d for d in documents}
    without = {k: v for k, v in os.environ.items() if k != VARIABLE}
    engines = {"mojifolia": {**without, VARIABLE: manifest}, "tesseract": without}
    totals = {(e, l): [0, 0, 0, 0, 0.0] for e in engines for l in ("ja", "en")}
    for name, page in PAGES.items():
        source, image, only = f"{pdfs}/{name}.pdf", Path(work) / f"{name}-{dpi}", Path(work) / f"{name}-{dpi}.pdf"
        which = ["-f", str(page), "-l", str(page)]
        run(["pdftoppm", "-r", dpi, "-png", *which, "-singlefile", source, str(image)])
        Image.open(f"{image}.png").convert("RGB").save(only, resolution=float(dpi), quality=90)
        text = run(["pdftotext", "-layout", *which, source, "-"])
        there = set(CAS.findall(unicodedata.normalize("NFKC", text)))
        rows = [r for r in documents[name]["components"] if r["cas"] in there]
        language = "ja" if documents[name]["language"] == "ja" else "en"
        for engine, env in engines.items():
            start = time.time()
            out = subprocess.run([chemilva, "mhlw", "extract-text", "--input", str(only)], env=env,
                                 capture_output=True, check=True, timeout=600).stdout.decode()
            result = score(out.splitlines(), rows) + [time.time() - start]
            Path(f"{image}.{engine}.txt").write_text(out)
            totals[engine, language] = [a + b for a, b in zip(totals[engine, language], result)]
            print(name, engine, result, file=sys.stderr, flush=True)
    for (engine, language), (cas, of, amounts, with_amount, seconds) in totals.items():
        print(json.dumps({"engine": engine, "language": language, "cas": f"{cas}/{of}",
                          "amounts": f"{amounts}/{with_amount}", "seconds": round(seconds, 1)}))


if __name__ == "__main__":
    main(*sys.argv[1:])
