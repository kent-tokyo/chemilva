#!/usr/bin/env python3
"""Compare Tesseract and ocrs-cjk on page images of the documents in company.json.

    company_ocr.py <pdf directory> <work directory> <ocrs binary> <model directory>

One composition page per document, rendered at 200 dpi. A row counts when its
CAS number is read, and its amount when every bound stands on the same visual
line as the CAS number. Neither engine's table layout is otherwise scored.
"""
import json
import re
import subprocess
import sys
import time
import unicodedata
from pathlib import Path

PAGES = {"ja03": 5, "ja08": 2, "ja12": 2, "ja13": 2, "ja26": 3, "ja29": 2, "ja31": 4,
         "ja33": 2, "ja43": 2, "ja45": 2, "en01": 2, "en02": 2, "en05": 3, "en06": 3,
         "en15": 2, "en34": 3, "en37": 2, "en42": 2, "en50": 2, "en51": 4}
CAS = re.compile(r"(?<![\d-])\d{2,7}-\d{2}-\d(?![\d-])")


def run(command):
    return subprocess.run(command, capture_output=True, check=True, timeout=600).stdout.decode()


def lines(words):
    """Words as (x, middle y, height, text), grouped into visual lines."""
    rows = []
    for x, y, h, text in sorted(words, key=lambda w: w[1]):
        if rows and abs(y - rows[-1][0]) < h * 0.6:
            rows[-1][1].append((x, text))
        else:
            rows.append((y, [(x, text)]))
    return [" ".join(t for _, t in sorted(row)) for _, row in rows]


def tesseract(image, language):
    out = run(["tesseract", str(image), "-", "-l", "jpn+eng" if language == "ja" else "eng",
               "--psm", "3", "tsv"])
    words = []
    for row in out.splitlines()[1:]:
        f = row.split("\t")
        if len(f) == 12 and f[0] == "5" and f[11].strip():
            words.append((int(f[6]), int(f[7]) + int(f[9]) / 2, int(f[9]), f[11]))
    return lines(words)


def ocrs(image, binary, models):
    out = run([binary, "--detect-model", f"{models}/PP-OCRv5_server_det_infer.onnx",
               "--rec-model", f"{models}/PP-OCRv5_server_rec_infer.onnx",
               "--alphabet-file", f"{models}/alphabet.txt", "--json", str(image)])
    words = []
    for paragraph in json.loads(out)["paragraphs"]:
        for line in paragraph["lines"]:
            xs, ys = zip(*line["vertices"])
            words.append((min(xs), (min(ys) + max(ys)) / 2, max(ys) - min(ys), line["text"]))
    return lines(words)


def score(found, rows):
    normal = [unicodedata.normalize("NFKC", line).replace(",", ".") for line in found]
    cas = amounts = with_amount = 0
    for row in rows:
        holding = [l for l in normal if row["cas"] in CAS.findall(l)]
        cas += bool(holding)
        wanted = [v for v in (row["min"], row["max"]) if v is not None]
        if wanted:
            with_amount += 1
            amounts += any(all(v in [float(n) for n in re.findall(r"\d+(?:\.\d+)?", CAS.sub(" ", l))]
                               for v in wanted) for l in holding)
    return [cas, len(rows), amounts, with_amount]


def main(pdfs, work, binary, models):
    documents = json.loads((Path(__file__).parent / "company.json").read_text())["documents"]
    documents = {d["id"]: d for d in documents}
    for name, page in PAGES.items():
        document = documents[name]
        image = Path(work) / name
        run(["pdftoppm", "-r", "200", "-png", "-f", str(page), "-l", str(page), "-singlefile",
             f"{pdfs}/{name}.pdf", str(image)])
        text = run(["pdftotext", "-layout", "-f", str(page), "-l", str(page), f"{pdfs}/{name}.pdf", "-"])
        # Only the rows that are on this page can be read from its image.
        there = set(CAS.findall(unicodedata.normalize("NFKC", text)))
        rows = [r for r in document["components"] if r["cas"] in there]
        result = {"id": name, "page": page, "language": document["language"]}
        for engine, read in (("tesseract", lambda p: tesseract(p, document["language"])),
                             ("ocrs", lambda p: ocrs(p, binary, models))):
            start = time.time()
            found = read(image.with_suffix(".png"))
            result[engine] = score(found, rows) + [round(time.time() - start, 1)]
            image.with_suffix(f".{engine}.txt").write_text("\n".join(found))
        print(json.dumps(result), flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
