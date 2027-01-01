"""Rule-based GHS classification of a mixture from ingredient categories.

This applies the calculation rules of the classification regulation (CLP,
Annex I). It is not a classification decision: tests on the mixture, bridging
and expert judgement are not applied. Data that are missing give
``undetermined``, never ``not_classified``; physical hazards are only listed.
"""
from __future__ import annotations
import json
from typing import Any, Mapping
from . import _native as _ext

__all__ = ["classify"]


def classify(mixture: Mapping[str, Any], *, rule_book: str = "clp",
             explain: bool = False) -> dict[str, Any]:
    """Classify ``mixture`` (percent values are decimal strings) and return the report.

    With ``explain``, each result held because the concentration ranges reach
    different results also says what would settle it (``resolution``).
    """
    return json.loads(_ext._classify_json(json.dumps(mixture, ensure_ascii=False), rule_book, explain))
