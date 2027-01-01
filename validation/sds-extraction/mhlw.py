#!/usr/bin/env python3
"""Fetch MHLW model SDS pages and measure the reader on them. See README.md.

    mhlw.py <chemilva binary> <cache directory> dev|test

The pages are not kept in this repository. The text is their table rows with
tab-separated cells; the expected values are read from the same cells by the
small parser below, which shares nothing with the reader.
"""
import hashlib
import html
import json
import re
import sys
import unicodedata
import urllib.request
from pathlib import Path

from evaluate import Tally, extract, score

URL = "https://anzeninfo.mhlw.go.jp/anzen/gmsds/{}.html"
DEV = ["108-88-3", "67-64-1", "64-17-5", "71-43-2", "67-56-1",
       "7664-93-9", "50-00-0", "1330-20-7", "110-54-3", "7697-37-2"]
TEST = ["100-41-4", "100-42-5", "79-01-6", "127-18-4", "75-09-2", "67-66-3", "56-23-5",
        "107-21-1", "67-63-0", "71-36-3", "78-93-3", "108-10-1", "141-78-6", "123-86-4",
        "109-99-9", "123-91-1", "75-05-8", "68-12-2", "7647-01-0", "7664-38-2",
        "1310-73-2", "1310-58-3", "7664-41-7", "7722-84-1", "64-19-7", "108-95-2",
        "62-53-3", "91-20-3", "106-46-7", "107-06-2"]


def rows(page):
    page = re.sub(r"(?is)<(script|style).*?</\1>", "", page)
    for row in re.findall(r"(?is)<tr.*?</tr>|<h\d.*?</h\d>", page):
        cells = re.findall(r"(?is)<t[dh][^>]*>(.*?)</t[dh]>", row) or [row]
        texts = [" ".join(html.unescape(re.sub(r"<[^>]*>", " ", c)).split()) for c in cells]
        yield [t for t in texts if t]


def expected(table):
    truth, inside = {}, False
    for cells in table:
        joined = "".join(cells)
        inside = (inside or "組成" in joined) and "応急措置" not in joined
        if not inside or len(cells) < 2:
            continue
        cells = [unicodedata.normalize("NFKC", c) for c in cells]
        key = cells[0].replace(" ", "")
        if "CAS" in key.upper() or "ＣＡＳ" in key:
            truth["cas"] = re.findall(r"\d{2,7}-\d{2}-\d", cells[1])
        elif key.startswith("濃度"):
            found = re.findall(r"\d+(?:\.\d+)?", cells[1])
            if len(found) == 1:
                value = float(found[0])
                upper = any(w in cells[1] for w in ("以下", "未満", "<", "≦"))
                lower = any(w in cells[1] for w in ("以上", "超", ">", "≧"))
                truth["min"] = None if upper else value
                truth["max"] = None if lower else value
            elif len(found) == 2:
                truth["min"], truth["max"] = map(float, found)
    return truth


def page_of(cas, cache):
    path = Path(cache) / f"{cas}.html"
    if not path.exists():
        with urllib.request.urlopen(URL.format(cas), timeout=60) as answer:
            path.write_bytes(answer.read())
    raw = path.read_bytes()
    for encoding in ("utf-8", "cp932"):
        try:
            return raw, raw.decode(encoding)
        except UnicodeDecodeError:
            pass
    return raw, raw.decode("cp932", "replace")


def main(binary, cache, split):
    tally, wrong, pages = Tally(), [], []
    for cas in DEV if split == "dev" else TEST:
        try:
            raw, page = page_of(cas, cache)
        except OSError as error:
            pages.append({"cas": cas, "skipped": str(error)})
            continue
        table = list(rows(page))
        truth = expected(table)
        if not truth.get("cas"):
            pages.append({"cas": cas, "skipped": "no composition table on the page"})
            continue
        pages.append({"cas": cas, "sha256": hashlib.sha256(raw).hexdigest(), "expected": truth})
        result = extract(binary, "\n".join("\t".join(r) for r in table if r))
        several = len(truth["cas"]) > 1
        # With several numbers on one line no amount belongs to any of them.
        wanted = [{"cas": number} if several else {**truth, "cas": number} for number in truth["cas"]]
        if score(tally, wanted, result, ["cas", "min", "max"]):
            wrong.append(cas)
    return {"source": URL, "pages": pages, "figures": tally, "wrong": wrong}


if __name__ == "__main__":
    print(json.dumps(main(*sys.argv[1:]), ensure_ascii=False, indent=1))
