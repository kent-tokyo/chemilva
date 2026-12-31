"""Local adapters for China's Catalogue of Hazardous Chemicals (危险化学品目录).

The 2015 edition is read from the ministry's classification table, which adds the
hazard categories to each catalogue number. Two later notices are separate
sources and stay separate snapshots. PyMuPDF is needed for the PDF files only.
"""
from html.parser import HTMLParser
import gzip
import re
from .common import clean, entry, join_cells
from .pdf import tables

LAW = "cn_hazchem"
PUBLISHER = "Chinese Ministry of Emergency Management"
SITE = "https://www.mem.gov.cn/"
TABLE_URL = SITE + "fw/cxfw/202605/W020260501391249442943.pdf"
DIESEL_URL = SITE + "gk/zfxxgkpt/fdzdgknr/202211/P020221107750004104671.pdf"
ADDITIONS_URL = SITE + "gk/zfxxgkpt/fdzdgknr/202604/t20260429_602103.shtml"
TERMS = "https://www.mem.gov.cn/"
HEADER = ["序号", "品名", "别名", "英文名", "CAS号", "危险性类别", "备注"]
NUMBERS = 2828
LIMITS = ("Catalogue evidence only. Absence is not proof that a chemical is not hazardous: "
          "unlisted chemicals still need classification. ")


def squeeze(value):
    """Undo justified spacing and line wraps in Chinese or CAS text."""
    return re.sub(r"\s+", "", clean(value))


def split_names(value):
    # A semicolon inside brackets belongs to one name.
    parts, depth, current = [], 0, ""
    for c in value:
        depth += (c in "([（［") - (c in ")]）］")
        if c in ";；" and depth <= 0:
            parts.append(current)
            current = ""
        else:
            current += c
    return [p.strip() for p in parts + [current] if p.strip()]


def unwrap(value):
    """Join wrapped English text: a wrap at a word end keeps its space, one inside
    a word has none."""
    return re.sub(r" +", " ", value.replace("\n", "")).strip()


def table_rows(path):
    """Yield (page, row, seven cells). None is a cell merged with the one above."""
    for pn, page, found in tables(path):
        if len(found) != 1 or found[0].col_count != 7:
            raise ValueError(f"unexpected table layout on page {pn}; review the source")
        for rn, (cells, geometry) in enumerate(zip(found[0].extract(), found[0].rows), 1):
            if rn == 1:
                if [squeeze(c) for c in cells] != HEADER:
                    raise ValueError(f"unexpected column headers on page {pn}; review the source")
                continue
            cells = list(cells)
            if cells[3] and "\n" in cells[3]:
                # The extracted table drops the space that ends a wrapped line.
                cells[3] = page.get_text("text", clip=geometry.cells[3])
            yield pn, rn, [None if c is None else clean(c) for c in cells]


def catalogue(path, retrieved):
    numbers = []
    for pn, rn, cells in table_rows(path):
        if cells[0]:
            number = int(squeeze(cells[0]))
            # The last item repeats its number at the top of each page.
            if number != len(numbers) or number != NUMBERS:
                if number != len(numbers) + 1:
                    raise ValueError(f"catalogue number {number} out of order on page {pn}")
                numbers.append([])
        elif not numbers:
            raise ValueError("first catalogue row has no number")
        if not cells[1]:
            raise ValueError(f"row without a name on page {pn}/{rn}; review the source")
        numbers[-1].append((pn, rn, cells))
    if len(numbers) != NUMBERS:
        raise ValueError(f"expected {NUMBERS} catalogue numbers, found {len(numbers)}")
    return [number_entry(n, rows) for n, rows in enumerate(numbers, 1)], dict(
        law=LAW, publisher=PUBLISHER, url=TABLE_URL, terms=TERMS,
        title="Catalogue of Hazardous Chemicals (2015), classification information table",
        scope="Catalogue numbers 1 to 2828 with aliases, CAS numbers, hazard categories and the "
              "highly toxic remark. One entry per number; every listed form is kept in "
              "source_row_json. Notices 2022-8 and 2026-3 are separate sources. No terms of reuse "
              "were found on the publisher's site.")


def number_entry(number, rows):
    names, cas, classes, remarks, forms = [], [], [], [], 0
    for _, _, (_, name, alias, english, cas_cell, hazard, note) in rows:
        name = squeeze(name)
        if number == NUMBERS:
            if name.startswith("常见品种如下"):
                continue
            name = re.sub(r"^\d+\.", "", name)
        remarks.append(squeeze(note))
        forms += 1
        names += [name, *split_names(squeeze(alias)), *split_names(unwrap(english or ""))]
        if cas_cell:
            cas.append(squeeze(cas_cell))
        if hazard:
            classes.append((name, hazard))
    # The remark is kept per form in source_row_json; one marked form marks the number.
    designation = "hazardous_chemical" + ("_highly_toxic" if "剧毒" in remarks else "")
    if number == NUMBERS:
        # The wording repeats per page and is cut across rows on the last one.
        classification = classes[0][1]
    elif len(rows) == 1:
        classification = classes[0][1] if classes else ""
    else:
        classification = "\n\n".join(f"{name}:\n{hazard}" for name, hazard in classes)
    pn, rn, _ = rows[0]
    codes = dict(entry_number=str(number), classification_raw=classification,
                 listed_forms=str(forms),
                 source_row_json=join_cells([cells for *_, cells in rows]), edition="2015")
    notes = LIMITS
    if number == 1674:
        codes["later_amendment"] = "2022-8; from 2023-01-01"
        notes += ("Notice 2022-8 replaced this item by diesel without the flash point limit from "
                  "2023-01-01. ")
    return entry(f"cn-hazchem:2015:{number}", names, "|".join(dict.fromkeys(cas)), designation, codes,
                 notes + "Raw rows: " + codes["source_row_json"],
                 f"PDF/page/{pn}/table-row/{rn}", "2015-05-01")


def diesel(path, retrieved):
    text = "".join(squeeze(page.get_text()) for _, page, _ in tables(path))
    wording = "将“1674柴油[闭杯闪点≤60℃]”调整为“1674柴油”"
    if wording not in text or "2022年第8号" not in text or "自2023年1月1日起施行" not in text:
        raise ValueError("Notice 2022-8 wording not found; review the source")
    codes = dict(entry_number="1674", notice="2022-8", source_row_json=join_cells([wording]))
    return [entry("cn-hazchem:2022-8:1674", ["柴油"], "", "hazardous_chemical", codes,
                  LIMITS + "Raw wording: " + codes["source_row_json"], "PDF/page/1", "2023-01-01")], dict(
        law=LAW, publisher=PUBLISHER, url=DIESEL_URL, terms=TERMS,
        title="Notice 2022-8 amending the Catalogue of Hazardous Chemicals (2015)",
        scope="Catalogue number 1674 only, not the whole catalogue. No terms of reuse were found "
              "on the publisher's site.")


class Rows(HTMLParser):
    """Table rows and visible text of a notice page."""

    def __init__(self):
        super().__init__()
        self.rows, self.text, self.cell, self.skip = [], [], None, 0

    def handle_starttag(self, tag, attrs):
        if tag in ("script", "style"):
            self.skip += 1
        elif tag == "tr":
            self.rows.append([])
        elif tag in ("td", "th") and self.rows:
            self.cell = []

    def handle_endtag(self, tag):
        if tag in ("script", "style"):
            self.skip -= 1
        elif tag in ("td", "th") and self.cell is not None:
            self.rows[-1].append(self.cell)
            self.cell = None
        elif tag == "p" and self.cell is not None:
            self.cell.append("\n")

    def handle_data(self, data):
        if not self.skip:
            self.text.append(data)
            if self.cell is not None:
                self.cell.append(data)


def additions(path, retrieved):
    raw = path.read_bytes()
    if raw.startswith(b"\x1f\x8b"):
        # The site sends gzip even when it was not asked for.
        raw = gzip.decompress(raw)
    page = Rows()
    page.feed(raw.decode("utf-8"))
    text = squeeze("".join(page.text))
    rows = [["\n".join(filter(None, map(squeeze, "".join(c).split("\n")))) for c in r] for r in page.rows]
    header = [HEADER[i] for i in (0, 1, 2, 4, 6)]
    start = next((i for i, r in enumerate(rows) if r == header), None)
    if start is None or "2026年第3号" not in text or "本公告自公布之日起施行" not in text:
        raise ValueError("Notice 2026-3 table not found; review the source")
    items = [r for r in rows[start + 1:] if len(r) == 5 and r[0]]
    if [r[0] for r in items] != ["1", "2", "3", "4", "5"]:
        raise ValueError("Notice 2026-3 must list five chemicals; review the source")
    published = re.search(r"发布日期：(\d{4})年(\d{2})月(\d{2})日", text)
    if not published:
        raise ValueError("publication date missing; review the source")
    entries = []
    for number, name, alias, cas, remark in items:
        codes = dict(notice="2026-3", notice_item=number, source_row_json=join_cells([number, name, alias, cas, remark]))
        aliases = [n for line in alias.split("\n") for n in split_names(line)]
        entries.append(entry(f"cn-hazchem:2026-3:{number}", [name, *aliases], cas,
                             "hazardous_chemical" + ("_highly_toxic" if remark == "剧毒" else ""), codes,
                             LIMITS + "The notice gives no hazard categories. Raw row: " + codes["source_row_json"],
                             f"HTML/table-row/{number}", "-".join(published.groups())))
    return entries, dict(
        law=LAW, publisher=PUBLISHER, url=ADDITIONS_URL, terms=TERMS,
        title="Notice 2026-3 adding five chemicals to the Catalogue of Hazardous Chemicals (2015)",
        scope="The five added chemicals only, not the whole catalogue. No terms of reuse were found "
              "on the publisher's site.")
