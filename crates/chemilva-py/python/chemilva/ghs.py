"""Published GHS facts, not hazard predictions or product-compliance decisions.

No third-party GHS database is redistributed. Acquire sources explicitly and
load the locally imported dataset array into Catalog. An unloaded default
catalog returns no_source_for_jurisdiction, never a safety determination.
"""
from __future__ import annotations
from dataclasses import dataclass
from functools import lru_cache
import json
from typing import Any, Iterable
from . import _native as _ext
from .regulatory import LookupError

__all__ = ["Catalog", "LookupResult", "LookupError", "lookup", "lookup_many", "endpoint_label",
           "statement", "signal_word", "sds_heading",
           "detect_sds_language", "detect_language", "check_sds_headings",
           "statement_source", "statement_languages", "label", "check_label"]


@dataclass(frozen=True)
class LookupResult:
    jurisdiction: str
    as_of: str
    state: str
    matches: list[dict[str, Any]]
    conflicting_endpoints: list[str]
    sources: dict[str, dict[str, Any]]


class Catalog:
    def __init__(self, datasets_json: str | None = None) -> None:
        self._catalog = _ext._GhsCatalog(datasets_json)

    def lookup(self, *, as_of: str, name: str | None = None,
               cas: str | None = None, jurisdiction: str = "JP") -> LookupResult:
        if (name is None) == (cas is None):
            raise ValueError("provide exactly one of name or cas")
        query = {"name": name} if name is not None else {"cas": cas}
        raw = self._catalog.lookup(json.dumps(query, ensure_ascii=False), jurisdiction, as_of)
        return LookupResult(**json.loads(raw))

    def lookup_many(self, queries: Iterable[dict[str, str]], *, as_of: str,
                    jurisdiction: str = "JP") -> list[LookupResult | LookupError]:
        raw = self._catalog.lookup_many(json.dumps(list(queries), ensure_ascii=False), jurisdiction, as_of)
        return [LookupError(i, r["error"]) if "error" in r else LookupResult(**r["result"])
                for i, r in enumerate(json.loads(raw))]


@lru_cache(maxsize=1)
def _default() -> Catalog:
    return Catalog()


def lookup(*, as_of: str, name: str | None = None, cas: str | None = None,
           jurisdiction: str = "JP", catalog: Catalog | None = None) -> LookupResult:
    return (catalog or _default()).lookup(name=name, cas=cas, jurisdiction=jurisdiction, as_of=as_of)


def lookup_many(queries: Iterable[dict[str, str]], *, as_of: str,
                jurisdiction: str = "JP", catalog: Catalog | None = None) -> list[LookupResult | LookupError]:
    return (catalog or _default()).lookup_many(queries, jurisdiction=jurisdiction, as_of=as_of)


def endpoint_label(key: str, lang: str = "ja") -> str | None:
    """Display name of a hazard endpoint key (ja, en, zh-cn, zh-tw, ko)."""
    return _ext._endpoint_label(key, lang)


def statement(code: str, lang: str = "ja") -> str | None:
    """Official wording of an H or P code; None when the sources give none."""
    return _ext._statement(code, lang)


def signal_word(word: str, lang: str = "ja") -> str | None:
    """The signal word "danger" or "warning" in one language."""
    return _ext._signal_word(word, lang)


def sds_heading(number: str, lang: str = "en") -> str | None:
    """SDS section ("2") or subsection ("2.2") title in an EU language, ja, ko or zh-tw."""
    return _ext._sds_heading(number, lang)


def detect_sds_language(text: str) -> str | None:
    """Language of an SDS text, from the section titles it prints."""
    return _ext._detect_sds_language(text)


def detect_language(text: str) -> dict[str, Any] | None:
    """Language of a text by its section titles or writing system, with the evidence."""
    return json.loads(_ext._detect_language(text))


def check_sds_headings(text: str, lang: str) -> dict[str, Any]:
    """Which of the sixteen published section titles of a language a text prints."""
    return json.loads(_ext._check_sds_headings(text, lang))


def statement_source(lang: str) -> dict[str, str]:
    """The document and version the statement texts of a language come from."""
    return json.loads(_ext._statement_source(lang))


def statement_languages(code: str) -> list[str]:
    """Languages that have a text for a statement code."""
    return _ext._statement_languages(code)


def label(request: dict[str, Any]) -> dict[str, Any]:
    """Label elements of declared categories in several languages.

    The request has classifications, hazard_statements,
    precautionary_statements, languages and rules ("clp" or "un"). Nothing is
    classified, chosen or translated; see requires_review and unresolved.
    """
    return json.loads(_ext._label_elements(json.dumps(request, ensure_ascii=False)))


def check_label(request: dict[str, Any]) -> dict[str, Any]:
    """Check a printed label against its declarations.

    The request has "elements" (as for label) and "printed" (pictograms,
    product_identifier, supplier and texts). The status "complete" says only
    that nothing was found; it is not an approval.
    """
    return json.loads(_ext._check_label(json.dumps(request, ensure_ascii=False)))
