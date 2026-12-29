#!/usr/bin/env python3
"""Rebuild data/jp-rulings.json from Japan Customs' published advance rulings.

Usage: build_rulings.py RETRIEVED_ON

Fetches the search results for chapters 28, 29 and 38 (事前教示回答事例) and
keeps a short extract of each. Reused under the Public Data License 1.0.
"""
from __future__ import annotations

import argparse
import html
import http.cookiejar
import json
import re
import time
import urllib.parse
import urllib.request
from pathlib import Path

BASE = "https://www.customs.go.jp/searchsv/"
TERMS = "https://www.customs.go.jp/kyotsu/rules.htm"
OUT = Path(__file__).resolve().parents[1] / "data" / "jp-rulings.json"
# A search returns at most two pages, so wide chapters are split.
RANGES = [
    ("2801", "2853"), ("2901", "2914"), ("2915", "2924"), ("2925", "2933"),
    ("2934", "2942"), ("3801", "3808"), ("3809", "3822"), ("3823", "3823"),
    ("38240", "38248"), ("382490", "382499"), ("382499999", "382499999"),
    ("3825", "3827"),
]
SUMMARY_CHARS = 240


def clean(cell: str) -> str:
    cell = re.sub(r"<br\s*/?>", " ", cell)
    return " ".join(html.unescape(re.sub("<[^>]*>", " ", cell)).split())


def rows(page: str):
    for row in re.findall(r"<tr[^>]*>(.*?)</tr>", page, re.S):
        cells = re.findall(r"<td[^>]*>(.*?)</td>", row, re.S)
        url = re.search(r'href="(https://www.customs.go.jp/tetsuzuki_search/[^"]*)"', row)
        if url and len(cells) >= 5:
            yield [clean(c) for c in cells[:5]], url.group(1)


def search(first: str, last: str):
    """Yield the rows of every result page of one tariff-number range."""
    opener = urllib.request.build_opener(
        urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
    form_page = opener.open(BASE + "jitsv001.jsp", timeout=60).read().decode("utf8", "replace")
    fields = hidden(form_page, "jit001form1")
    fields.update({
        "$Search_Radio_Target$": "30", "$Search_Combo_Refine_All$": "0",
        "$Search_Text_Item_CstnoF$": first, "$Search_Text_Item_CstnoT$": last,
        "$Search_Internal_CstnoF$": first.ljust(9, "0"),
        "$Search_Internal_CstnoT$": last.ljust(9, "9"),
        "$Search_Text_Item_SortVal$": "10", "$Search_Combo_Refine_SortOpt$": "0",
        "$Search_Select_Item_Viewcnt$": "100",
    })
    start = 1
    while True:
        data = urllib.parse.urlencode(fields).encode()
        page = opener.open(BASE + "Result", data, timeout=90).read().decode("utf8", "replace")
        found = list(rows(page))
        yield from found
        total = re.search(r"(\d+)\s*件見つかりました", re.sub("<[^>]*>", "", page))
        start += 100
        if not total or start > int(total.group(1)):
            return
        fields = hidden(page, "jit001form2")
        fields.update({"$Search_StartRange$": str(start), "$Search_EndRange$": str(start + 99)})
        time.sleep(2)


def hidden(page: str, form: str) -> dict[str, str]:
    body = page[page.index(f'name="{form}"'):]
    body = body[:body.index("</form>")]
    fields = {}
    for tag in re.findall(r'<input[^>]*type="hidden"[^>]*>', body):
        name = re.search(r'name="?([^"\s>/]+)', tag).group(1)
        value = re.search(r'value="?([^"\s>]*)', tag)
        fields[name] = value.group(1) if value else ""
    return fields


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("retrieved_on")
    args = parser.parse_args()
    rulings = {}
    for first, last in RANGES:
        for (number, name, text, ident, date), url in search(first, last):
            rulings[ident] = {
                "id": ident,
                "code": number,
                "name": name,
                "summary": text[:SUMMARY_CHARS],
                "date": f"{date[:4]}-{date[4:6]}-{date[6:]}",
                "url": url,
            }
        time.sleep(2)
    head = json.dumps({
        "retrieved_on": args.retrieved_on,
        "publisher": "税関 (Japan Customs), Ministry of Finance",
        "terms_url": TERMS,
        "attribution": "出典：税関ホームページ 事前教示回答事例（品目分類関係）を加工して作成",
    }, ensure_ascii=False, indent=1)[:-2]
    lines = ",\n".join(
        json.dumps(rulings[k], ensure_ascii=False, separators=(",", ":")) for k in sorted(rulings))
    OUT.write_text(f'{head},\n "rulings": [\n{lines}\n ]\n}}\n', encoding="utf-8")
    print(len(rulings))


if __name__ == "__main__":
    main()
