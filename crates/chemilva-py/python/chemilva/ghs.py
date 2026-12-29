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
           "detect_sds_language"]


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
    """SDS section ("2") or subsection ("2.2") title in an EU language, ko or zh-tw."""
    return _ext._sds_heading(number, lang)


def detect_sds_language(text: str) -> str | None:
    """Language of an SDS text, from the section titles it prints."""
    return _ext._detect_sds_language(text)
