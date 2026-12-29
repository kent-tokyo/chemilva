"""Checks for carrying dangerous goods.

``check_jp_road`` covers road carriage under Japan's Fire Service Act;
``jp_ship`` and ``jp_air`` look up Japan's lists for carriage by sea and air;
``us49`` answers questions about the US rules of 49 CFR. None is a compliance
decision. The IMDG Code and IATA are not covered.
"""
from __future__ import annotations
import json
from typing import Any, Mapping
from . import _native as _ext

__all__ = ["check_jp_road", "jp_air", "jp_ship", "us49"]


def check_jp_road(load: Mapping[str, Any]) -> dict[str, Any]:
    """Check ``load`` (quantities are decimal strings) and return the report."""
    return json.loads(_ext._transport_jp_road_json(json.dumps(load, ensure_ascii=False)))


def jp_air(request: Mapping[str, Any]) -> dict[str, Any]:
    """Answer ``request``, a mapping with an ``op``: ``lookup`` or ``search``."""
    return json.loads(_ext._transport_jp_air_json(json.dumps(request, ensure_ascii=False)))


def jp_ship(request: Mapping[str, Any]) -> dict[str, Any]:
    """Answer ``request``, a mapping with an ``op``: ``lookup`` or ``search``."""
    return json.loads(_ext._transport_jp_ship_json(json.dumps(request, ensure_ascii=False)))


def us49(request: Mapping[str, Any]) -> dict[str, Any]:
    """Answer ``request``, a mapping with an ``op``: ``lookup``, ``search``,
    ``packing_group``, ``precedence`` or ``segregation`` (``mode``:
    ``highway``, ``vessel`` or ``aircraft``)."""
    return json.loads(_ext._transport_us49_json(json.dumps(request, ensure_ascii=False)))
