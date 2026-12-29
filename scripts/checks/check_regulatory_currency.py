#!/usr/bin/env python3
"""Is the bundled regulatory data still what the publishers publish?

Downloads each official source and compares it with the archived copy, and
reports how old the last verification is. Needs network access, so it runs on a
schedule and never in the test suite. Exit status 1: a source changed, could not
be checked, or the verification is nearly out of date.
"""
import argparse
import datetime as dt
import gzip
import hashlib
import json
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT / "crates/chemilva-regulatory/data"
TRANSPORT = ROOT / "crates/chemilva-transport/data"
JP_SHIP_PAGE = "https://www.mlit.go.jp/maritime/maritime_fr8_000016.html"
MAX_AGE_DAYS, WARN_DAYS, FAIL_DAYS = 90, 30, 7
ATTEMPTS = 3
MAX_SHOWN = 40
PAGE = "https://www.mhlw.go.jp/stf/seisakunitsuite/bunya/0000099121_00005.html"


def fetch(url: str) -> bytes:
    request = urllib.request.Request(
        url, headers={"User-Agent": "chematic-source-check", "Accept-Encoding": "gzip"}
    )
    for attempt in range(ATTEMPTS):
        try:
            with urllib.request.urlopen(request, timeout=120) as response:
                body = response.read()
                if response.headers.get("Content-Encoding") == "gzip":
                    return gzip.decompress(body)
                return body
        except OSError as error:  # includes timeouts and HTTP errors
            if attempt == ATTEMPTS - 1:
                raise
            print(f"{url}: {error}; trying again", flush=True)
            time.sleep(30 * (attempt + 1))
    raise AssertionError("unreachable")


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def egov_changes():
    """Laws whose enforced revision is not the newest one archived."""
    newest: dict[str, str] = {}
    for path in [*DATA.glob("registry/*-law.json"), DATA / "registry/pdscl-act.json",
                 DATA / "mixture/prtr-act.json", DATA / "mixture/prtr-order.json"]:
        data = load(path)
        law, revision = data["law_info"]["law_id"], data["revision_info"]["law_revision_id"]
        newest[law] = max(revision, newest.get(law, ""))
    for law, archived in sorted(newest.items()):
        url = f"https://laws.e-gov.go.jp/api/2/law_data/{law}?response_format=json"
        current = json.loads(fetch(url))["revision_info"]["law_revision_id"]
        yield f"e-Gov {law}", None if current == archived else f"{archived} -> {current}"


def workbook_change(snapshot: Path, importer: str, key: str):
    """Compare a published workbook by content: its bytes may differ per download."""
    data = load(snapshot)
    raw = fetch(data["source"]["download_url"])
    if hashlib.sha256(raw).hexdigest() == data["source"]["sha256"]:
        return None
    with tempfile.TemporaryDirectory() as tmp:
        book, out = Path(tmp) / "source.xlsx", Path(tmp) / "new.json"
        book.write_bytes(raw)
        subprocess.run([sys.executable, str(ROOT / "scripts/generators" / importer), str(book),
                        "--retrieved-on", data["source"]["retrieved_on"], "--output", str(out)],
                       check=True, cwd=ROOT)

        def rows(value):
            # The row numbers and the order of one substance's designations
            # differ between downloads without the content changing.
            def content(record):
                kept = {k: v for k, v in record.items() if k not in ("source_row", "source_locator", "id")}
                if "designations" in kept:
                    kept["designations"] = sorted(kept["designations"], key=lambda d: json.dumps(d, sort_keys=True))
                return json.dumps(kept, ensure_ascii=False, sort_keys=True)

            return {content(record) for record in value[key]}

        old, new = load(snapshot), load(out)
        gone, added = sorted(rows(old) - rows(new)), sorted(rows(new) - rows(old))
        if not gone and not added and len(old[key]) == len(new[key]):
            return None
        for sign, lines in (("-", gone), ("+", added)):
            for line in lines[:MAX_SHOWN]:
                print(f"{sign} {line}")
        return (f"contents differ from the archived workbook: {len(old[key])} -> {len(new[key])} records, "
                f"{len(gone)} archived records gone or changed, {len(added)} new or changed")


def ishl_list_changes():
    """The three ISHL obligation lists: same bytes, and still linked by MHLW."""
    names = {"exposure": "exposure-limits", "carcinogen": "carcinogens", "skin": "skin"}
    page = fetch(PAGE).decode("utf-8", "replace")
    for name in names.values():
        data = load(DATA / f"registry/jp-ishl-{name}.json")
        url = data["source"]["download_url"]
        if url.removeprefix("https://www.mhlw.go.jp") not in page:
            yield f"MHLW {name}", "the list page no longer links the archived file"
        elif hashlib.sha256(fetch(url)).hexdigest() != data["source"]["sha256"]:
            yield f"MHLW {name}", "the published workbook changed"
        else:
            yield f"MHLW {name}", None


def transport_changes():
    """The notices and CFR parts behind the transport tables.

    The sea list from 2027 was applied by hand from the gazette; a new version of
    the consolidated PDF of the Ministry is what this watches for.
    """
    ship = load(TRANSPORT / "jp-ship.json")["source"]
    page = fetch(JP_SHIP_PAGE).decode("utf-8", "replace")
    if ship["url"].removeprefix("https://www.mlit.go.jp") not in page:
        yield "MLIT sea list", "the page no longer links the archived PDF"
    elif hashlib.sha256(fetch(ship["url"])).hexdigest() != ship["sha256"]:
        yield "MLIT sea list", "the published PDF changed"
    else:
        yield "MLIT sea list", None
    air = load(TRANSPORT / "jp-air.json")["source"]
    changed = hashlib.sha256(fetch(air["url"])).hexdigest() != air["sha256"]
    yield "JCAB air list", "the published PDF changed" if changed else None
    archived = load(TRANSPORT / "us-hmt.json")["source"]["amended_as_of"]
    for part in (172, 173, 175, 176, 177):
        url = f"https://www.ecfr.gov/api/versioner/v1/versions/title-49.json?part={part}"
        newest = max(v["amendment_date"] for v in json.loads(fetch(url))["content_versions"])
        yield f"49 CFR {part}", f"amended {newest}, after {archived}" if newest > archived else None


def verified_dates():
    for path in [DATA / "jp-kakanho.json", *DATA.glob("registry/jp-*.json")]:
        data = load(path)
        if data.get("coverage_basis") == "enacted_projection":
            yield path.name, dt.date.fromisoformat(data["coverage"]["until"])
        elif data.get("coverage", {}).get("until") is None:
            verified = dt.date.fromisoformat(data["source"]["retrieved_on"])
            yield path.name, verified + dt.timedelta(days=MAX_AGE_DAYS)
    rules = load(DATA / "mixture/jp-prtr-rules.json")
    yield "jp-prtr-rules.json", dt.date.fromisoformat(rules["verified_through"]) + dt.timedelta(days=MAX_AGE_DAYS)


def age_report(today: dt.date):
    for name, deadline in verified_dates():
        left = (deadline - today).days
        if left <= FAIL_DAYS:
            yield "error", f"{name}: verification ends {deadline} ({left} days)"
        elif left <= WARN_DAYS:
            yield "warning", f"{name}: verification ends {deadline} ({left} days)"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--today", type=dt.date.fromisoformat, default=dt.date.today())
    parser.add_argument("--offline", action="store_true", help="only check the dates")
    args = parser.parse_args()
    failed = False
    for level, message in age_report(args.today):
        print(f"::{level}::{message}")
        failed |= level == "error"
    if not args.offline:
        checks = [
            ("NITE PRTR list", lambda: [("NITE PRTR list", workbook_change(
                DATA / "jp-kakanho.json", "import_jp_regulatory.py", "substances"))]),
            ("MHLW ISHL list", lambda: [("MHLW ISHL list", workbook_change(
                DATA / "registry/jp-ishl.json", "import_regulatory_ishl.py", "entries"))]),
            ("MHLW ISHL obligation lists", lambda: list(ishl_list_changes())),
            ("e-Gov", lambda: list(egov_changes())),
            ("transport sources", lambda: list(transport_changes())),
        ]
        for name, check in checks:
            try:
                for source, change in check():
                    print(f"::error::{source}: {change}" if change else f"{source}: unchanged")
                    failed |= change is not None
            except Exception as error:  # an unchecked source is not a current one
                print(f"::error::{name}: could not check ({error})")
                failed = True
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
