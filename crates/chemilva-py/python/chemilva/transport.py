"""Road carriage of Fire Service Act dangerous goods in Japan.

The multiple of the designated quantity, hazard grade, container cautions,
coverings and mixed loading. It is not a compliance decision; sea and air
transport are not covered.
"""
from __future__ import annotations
import json
from typing import Any, Mapping
from . import _native as _ext

__all__ = ["check_jp_road"]


def check_jp_road(load: Mapping[str, Any]) -> dict[str, Any]:
    """Check ``load`` (quantities are decimal strings) and return the report."""
    return json.loads(_ext._transport_jp_road_json(json.dumps(load, ensure_ascii=False)))
