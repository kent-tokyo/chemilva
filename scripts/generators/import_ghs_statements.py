#!/usr/bin/env python3
"""Build the official GHS statement texts bundled with chemilva-ghs.

Sources (download into one directory, then pass it):

* clp.<lang>   CLP Regulation (EC) 1272/2008, consolidated 02008R1272-20250901
* reach.<lang> Commission Regulation (EU) 2020/878 (REACH Annex II)
  both from https://publications.europa.eu/resource/celex/<id> with
  `Accept: application/xhtml+xml` and `Accept-Language: <3-letter language>`
* ja-annex3.pdf UN GHS annex 3 (Japanese provisional translation), MHLW:
  https://www.mhlw.go.jp/bunya/roudoukijun/anzeneisei55/pdf/f01-03.pdf
* ja-sds.pdf    MHLW material quoting the 16 section titles of JIS Z 7253:2019:
  https://www.mhlw.go.jp/content/11201000/001266476.pdf
* ja-annex4.pdf UN GHS annex 4 (Japanese provisional translation), MHLW, whose
  titles are spelled differently and are only used to recognise a language:
  https://www.mhlw.go.jp/bunya/roudoukijun/anzeneisei55/pdf/f01-04.pdf
* ko-annex2.pdf, ko-annex4.pdf  annexes 2 and 4 of the Ministry of Employment
  and Labor notice on classification, labelling and MSDS, from
  https://www.law.go.kr/LSW/flDownload.do?flSeq=155421599 and flSeq=155421617
  (linked from admRulSeq=2100000262720)
* zh-tw-annex3.pdf, zh-tw-annex4.pdf  UN GHS annexes 3 and 4 in Traditional
  Chinese (Taiwan OSHA), https://ghs.osha.gov.tw/CHT/intro/purple.aspx

EUH201/201A and EUH209/209A are printed as one entry holding two texts and are
left out. Irish has no consolidated CLP or REACH text, so it has statements only (they are
part of the CLP annexes in every language version). Needs lxml and pdfplumber.

    python3 scripts/generators/import_ghs_statements.py DIRECTORY
"""
import argparse
import hashlib
import json
import re
import unicodedata
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import lxml.html
import pdfplumber

OUTPUT = Path(__file__).resolve().parents[2] / "crates/chemilva-ghs/data/statements.json"

# Publications Office language code -> BCP 47 tag.
EU = {
    "bul": "bg", "spa": "es", "ces": "cs", "dan": "da", "deu": "de",
    "est": "et", "ell": "el", "eng": "en", "fra": "fr", "hrv": "hr",
    "ita": "it", "lav": "lv", "lit": "lt", "hun": "hu", "mlt": "mt",
    "nld": "nl", "pol": "pl", "por": "pt", "ron": "ro", "slk": "sk",
    "slv": "sl", "fin": "fi", "swe": "sv",
}
TABLE_LANGUAGES = {
    "BG": "bg", "ES": "es", "CS": "cs", "DA": "da", "DE": "de", "ET": "et",
    "EL": "el", "EN": "en", "FR": "fr", "GA": "ga", "HR": "hr", "IT": "it",
    "LV": "lv", "LT": "lt", "HU": "hu", "MT": "mt", "NL": "nl", "PL": "pl",
    "PT": "pt", "RO": "ro", "SK": "sk", "SL": "sl", "FI": "fi", "SV": "sv",
}
CODE = re.compile(r"(?:EUH\d{3}A?|H\d{3}(?:[FDfd]{1,2}|i)?|P\d{3})(?:\+(?:H\d{3}[FDfdi]*|P\d{3}))*")


def marked(text):
    """Drop the consolidation markers (▼M4, ►C9 … ◄) and collapse spaces."""
    text = re.sub(r"[▼►][A-Z]\d*|◄", "", text)
    return re.sub(r"\s+", " ", text).strip()


def document(path):
    raw = re.sub(rb'src="data:[^"]*"', b"", path.read_bytes())
    return lxml.html.fromstring(raw)


def local(element):
    return element.tag.split("}")[-1] if isinstance(element.tag, str) else ""


def table_rows(path):
    return [
        [marked("".join(c.itertext())) for c in tr if local(c) in ("td", "th")]
        for tr in document(path).iter("{*}tr", "tr")
    ]


def paragraphs(path):
    return [marked("".join(p.itertext())) for p in document(path).iter("{*}p", "p")]


def code_of(text):
    code = unicodedata.normalize("NFKC", re.sub(r"\s+", "", text))
    return code if CODE.fullmatch(code) else None


def eu_statements(rows):
    """Annex III and IV list each statement as a header row, then one row per language."""
    found, code = {}, None
    for row in rows:
        if len(row) >= 2 and row[1] == "Language":
            code = code_of(row[0])
        elif code and len(row) == 3 and not row[0] and row[1] in TABLE_LANGUAGES:
            text = row[2]
            if text and not text.startswith("—"):
                found.setdefault(code, {}).setdefault(TABLE_LANGUAGES[row[1]], text)
        elif len(row) >= 2 and row[0]:
            code = None
    return found


def signal_words(path):
    """The signal words of the flammable liquids label table (Danger, Danger, Warning)."""
    rows = [row for row in table_rows(path) if any(row)]  # marker rows are empty
    for row, following in zip(rows, rows[1:]):
        if len(row) == 4 and len(following) == 4 and all(
            following[i].startswith(h) for i, h in ((1, "H224"), (2, "H225"), (3, "H226"))
        ):
            if row[1] != row[2] or row[1] == row[3]:
                raise ValueError(f"{path.name}: unexpected signal words {row}")
            return {"danger": row[1], "warning": row[3]}
    raise ValueError(f"{path.name}: signal word row not found")


def headings(directory):
    """Section and subsection titles of Annex II, aligned by paragraph position."""
    english = paragraphs(directory / "reach.eng")
    sections, subsections = {}, {}
    for index, text in enumerate(english):
        match = re.match(r"SECTION (\d+):", text)
        if match:
            sections[match.group(1)] = index
        match = re.match(r"(\d{1,2}\.\d)\. \S", text)
        if match and not match.group(1).startswith("0."):
            subsections[match.group(1)] = index
    if len(sections) != 16:
        raise ValueError(f"expected 16 sections, found {len(sections)}")
    result = {}
    for three, tag in EU.items():
        text = paragraphs(directory / f"reach.{three}")
        if len(text) != len(english):
            raise ValueError(f"reach.{three}: paragraph layout differs from English")
        titles = {}
        for number, index in sections.items():
            # "SECTION 1: …", "RUBRIQUE 1 — …", "1 SKIRSNIS. …", "1. SZAKASZ: …"
            title = re.sub(rf"^\D{{0,30}}?{number}\.?(\s*[^\W\d]+[.:])?\s*[:—–.-]?\s*", "", text[index])
            titles[number] = title
        for number, index in subsections.items():
            if not text[index].startswith(number):
                raise ValueError(f"reach.{three}: {number} is not at its position")
            titles[number] = text[index][len(number):].lstrip(". ")
        # Some versions close the quoted amending text inside the last title.
        titles = {n: t.rstrip("”“\"") for n, t in titles.items()}
        result[tag] = titles
    return result


def cell_text(cell, joiner=""):
    """Join wrapped lines; the Japanese PDF writes ℃ as a zero and a C.

    Korean wraps between words, so its lines are joined with a space.
    """
    text = re.sub(r"(?<=[A-Za-z]) *\n(?=[A-Za-z])", " ", cell).replace("\n", joiner)
    return text.replace("０C", "°C").strip()


def pdf_statements(path, columns, script, joiner=""):
    found = {}
    with pdfplumber.open(path) as pdf:
        for page in pdf.pages:
            for table in page.extract_tables():
                # Code, statement, class, category[, conditions]. Header rows are
                # missing on some pages, so every row is read by its code.
                if len(table[0]) < columns:
                    continue
                for row in table:
                    code = code_of(row[0] or "")
                    if code and row[1] and re.search(script, row[1]):
                        # Korea marks footnotes as (주1) after some statements.
                        text = re.sub(r"\s*\(주\d+\)", "", cell_text(row[1], joiner))
                        found.setdefault(code, text)
    return found


def pdf_headings(path, pattern):
    """The sixteen section titles of an SDS annex, one per line."""
    with pdfplumber.open(path) as pdf:
        lines = [l for page in pdf.pages for l in (page.extract_text() or "").split("\n")]
    titles = {}
    for line in lines:
        match = re.match(pattern, line)
        if match and 1 <= int(match.group(1)) <= 16:
            titles.setdefault(match.group(1), re.sub(r"\s+", " ", match.group(2)).strip())
    if len(titles) != 16:
        raise ValueError(f"{path.name}: expected 16 headings, found {len(titles)}")
    return dict(sorted(titles.items(), key=lambda item: int(item[0])))


def japanese_headings(path):
    """Section titles from a two-column page: the title ends its line."""
    with pdfplumber.open(path) as pdf:
        for page in pdf.pages:
            titles = {}
            for line in (page.extract_text() or "").split("\n"):
                line = unicodedata.normalize("NFKC", line)
                line = re.sub(r" \d$", "", line)  # the page number
                match = re.search(r"(?:^| )(\d{1,2}) +([^\d\s]\S*)$", line)
                if match and 1 <= int(match.group(1)) <= 16:
                    titles[match.group(1)] = match.group(2)  # not the page title above the table
            if len(titles) == 16:
                return dict(sorted(titles.items(), key=lambda item: int(item[0])))
    raise ValueError(f"{path.name}: the 16 titles were not found")


def japanese_aliases(path):
    """The list in A4.2.3.1 of annex 4."""
    with pdfplumber.open(path) as pdf:
        lines = [l for page in pdf.pages for l in (page.extract_text() or "").split("\n")]
    start = next(i for i, l in enumerate(lines) if l.startswith("A4.2.3.1"))
    titles = {}
    for line in lines[start:]:
        match = re.match(r"\s*(\d{1,2})\.\s+(\S.*?)\s*$", unicodedata.normalize("NFKC", line))
        if match and int(match.group(1)) == len(titles) + 1:
            titles[match.group(1)] = match.group(2).replace(" ", "")
        if len(titles) == 16:
            return titles
    raise ValueError(f"{path.name}: the 16 titles were not found")


# Traditional Chinese and Korean: file, table width and script of the text.
OTHER = {
    "ko": ("ko-annex2.pdf", 2, r"[가-힣]", " "),
    "zh-tw": ("zh-tw-annex3.pdf", 4, r"[一-龠]", ""),
}
OTHER_HEADINGS = {
    "ko": ("ko-annex4.pdf", r"\s*(\d{1,2})\.\s+(.+?)\s*$"),
    "zh-tw": ("zh-tw-annex4.pdf", r"\s*A4\.3\.(\d{1,2})\s*第\S+項\s*[—–-]+\s*(.+?)\s*$"),
}


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("directory", type=Path)
    directory = parser.parse_args().directory

    english = directory / "clp.eng"
    statements = eu_statements(table_rows(english))
    japanese = pdf_statements(directory / "ja-annex3.pdf", 4, r"[ぁ-んァ-ヶ一-龠]")
    for code, text in japanese.items():
        statements.setdefault(code, {})["ja"] = text
    for tag, (name, columns, script, joiner) in OTHER.items():
        for code, text in pdf_statements(directory / name, columns, script, joiner).items():
            statements.setdefault(code, {})[tag] = text
    with ProcessPoolExecutor() as pool:
        words = dict(zip(EU.values(), pool.map(signal_words, [directory / f"clp.{l}" for l in EU])))
    words["ja"] = {"danger": "危険", "warning": "警告"}
    words["ko"] = {"danger": "위험", "warning": "경고"}
    words["zh-tw"] = {"danger": "危險", "warning": "警告"}

    sources = [
        {"file": "clp", "title": "Regulation (EC) No 1272/2008, consolidated 2025-09-01",
         "url": "https://publications.europa.eu/resource/celex/02008R1272-20250901",
         "sha256": {EU[l]: sha256(directory / f"clp.{l}") for l in EU}},
        {"file": "reach", "title": "Commission Regulation (EU) 2020/878 (REACH Annex II)",
         "url": "https://publications.europa.eu/resource/celex/32020R0878",
         "sha256": {EU[l]: sha256(directory / f"reach.{l}") for l in EU}},
        {"file": "ja-annex3.pdf", "title": "UN GHS Rev.7 annex 3, Japanese provisional translation (MHLW)",
         "url": "https://www.mhlw.go.jp/bunya/roudoukijun/anzeneisei55/pdf/f01-03.pdf",
         "sha256": {"ja": sha256(directory / "ja-annex3.pdf")}},
        {"file": "ja-sds.pdf", "retrieved": "2026-12-30",
         "title": "SDS section titles of JIS Z 7253:2019 as listed by MHLW",
         "url": "https://www.mhlw.go.jp/content/11201000/001266476.pdf",
         "sha256": {"ja": sha256(directory / "ja-sds.pdf")}},
        {"file": "ja-annex4.pdf", "retrieved": "2026-12-30", "title": "UN GHS Rev.7 annex 4, Japanese provisional translation (MHLW)",
         "url": "https://www.mhlw.go.jp/bunya/roudoukijun/anzeneisei55/pdf/f01-04.pdf",
         "sha256": {"ja": sha256(directory / "ja-annex4.pdf")}},
        {"file": "ko-annex2.pdf, ko-annex4.pdf",
         "title": "Korea, Ministry of Employment and Labor notice on classification, labelling and MSDS, annexes 2 and 4",
         "url": "https://www.law.go.kr/LSW/admRulInfoP.do?admRulSeq=2100000262720",
         "sha256": {"annex2": sha256(directory / "ko-annex2.pdf"), "annex4": sha256(directory / "ko-annex4.pdf")}},
        {"file": "zh-tw-annex3.pdf, zh-tw-annex4.pdf",
         "title": "UN GHS annexes 3 and 4, Traditional Chinese (Taiwan OSHA)",
         "url": "https://ghs.osha.gov.tw/CHT/intro/purple.aspx",
         "sha256": {"annex3": sha256(directory / "zh-tw-annex3.pdf"), "annex4": sha256(directory / "zh-tw-annex4.pdf")}},
    ]
    all_headings = headings(directory)
    all_headings["ja"] = japanese_headings(directory / "ja-sds.pdf")
    aliases = {"ja": japanese_aliases(directory / "ja-annex4.pdf")}
    for tag, (name, pattern) in OTHER_HEADINGS.items():
        all_headings[tag] = pdf_headings(directory / name, pattern)
    data = {
        "retrieved": "2026-12-29",
        "sources": sources,
        "statements": {c: dict(sorted(statements[c].items())) for c in sorted(statements)},
        "signal_words": dict(sorted(words.items())),
        "headings": dict(sorted(all_headings.items())),
        "heading_aliases": aliases,
    }
    OUTPUT.parent.mkdir(exist_ok=True)
    OUTPUT.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    counts = {}
    for texts in data["statements"].values():
        for tag in texts:
            counts[tag] = counts.get(tag, 0) + 1
    print(len(data["statements"]), "codes;", counts)


if __name__ == "__main__":
    main()
