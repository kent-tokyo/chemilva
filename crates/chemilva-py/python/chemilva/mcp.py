"""MCP (Model Context Protocol) server over stdio: ``chemilva-mcp``.

Every tool reads only the arguments it is given and the data bundled in the
package: no network, no files, nothing written. Results are the same as the
Python API's, with their sources, basis date and what was not evaluated. None
is a compliance or classification decision.
"""
from __future__ import annotations

import dataclasses
import json
import sys
from typing import Any, Callable, IO

from . import classify, hs, regulatory, sds, transport

__all__ = ["main", "serve", "handle"]

PROTOCOL_VERSIONS = ("2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25")
MAX_MESSAGE_BYTES = 1024 * 1024
LAWS = (
    "jp_prtr", "jp_ishl", "jp_ishl_exposure_limit", "jp_ishl_carcinogen",
    "jp_ishl_skin", "jp_pdscl", "jp_cscl",
)
_DATE = {"type": "string", "description": "Basis date, YYYY-MM-DD"}


def _schema(properties: dict[str, Any], required: list[str]) -> dict[str, Any]:
    return {"type": "object", "properties": properties, "required": required,
            "additionalProperties": False}


def _check_regulation(a: dict[str, Any]) -> Any:
    query = {"cas": a.get("cas"), "name": a.get("name"), "as_of": a["as_of"]}
    # The PRTR/SDS list has its own lookup; the registry holds the other laws.
    if a["law"] == "jp_prtr":
        return dataclasses.asdict(regulatory.lookup(**query))
    return dataclasses.asdict(regulatory.screen(law=a["law"], **query))


def _classify_mixture(a: dict[str, Any]) -> Any:
    return classify.classify(a["mixture"], rule_book=a.get("rule_book", "clp"),
                             explain=a.get("explain", False))


def _validate_sds(a: dict[str, Any]) -> Any:
    return sds.validate_detailed(a["document"])


def _search_hs_code(a: dict[str, Any]) -> Any:
    return hs.search(a["text"], as_of=a["as_of"], direction=a.get("direction", "import"))


def _lookup_un_number(a: dict[str, Any]) -> Any:
    lookup = {"us49": transport.us49, "jp_air": transport.jp_air, "jp_ship": transport.jp_ship}
    rules = a.get("rules", "us49")
    if rules not in lookup:
        raise ValueError("rules must be us49, jp_air or jp_ship")
    request = {"op": "lookup", "number": a["number"]}
    if "as_of" in a:
        # Only Japan's lists are bundled by edition; dropping the date for the
        # US table would answer for a day nobody asked about.
        if rules == "us49":
            raise ValueError("us49 has no editions to choose by date: omit as_of; "
                             "the source states how far it is amended")
        request["as_of"] = a["as_of"]
    return lookup[rules](request)


_TOOLS: dict[str, tuple[str, dict[str, Any], Callable[[dict[str, Any]], Any]]] = {
    "check_japanese_regulation": (
        "Check a CAS number or exact listed Japanese name against one bundled Japanese "
        "chemical law list. A match needs review; no match does not mean unregulated.",
        _schema({"law": {"type": "string", "enum": list(LAWS)},
                 "as_of": _DATE,
                 "cas": {"type": "string", "description": "CAS number; give cas or name"},
                 "name": {"type": "string", "description": "Exact listed name; give cas or name"}},
                ["law", "as_of"]),
        _check_regulation,
    ),
    "classify_ghs_mixture": (
        "Calculate the GHS classification of a mixture from its ingredients' published "
        "categories by the CLP or JIS Z 7252 calculation rules. Not a classification decision.",
        _schema({"mixture": {"type": "object", "description":
                 '{"id", "complete": bool, "components": [{"id", "basis": "mass_percent", '
                 '"concentration": {"min": "10", "max": "10"}, '
                 '"classifications": {"carcinogenicity": "Category 2"}}]}'},
                 "rule_book": {"type": "string", "enum": ["clp", "jis"]},
                 "explain": {"type": "boolean", "description":
                             "Also say what would settle results held by concentration ranges"}},
                ["mixture"]),
        _classify_mixture,
    ),
    "validate_sds": (
        "Check a 16-section safety data sheet held as Chemilva's structured JSON for "
        "missing sections and inconsistencies. A clean report is not legal sufficiency.",
        _schema({"document": {"type": "object"}}, ["document"]),
        _validate_sds,
    ),
    "search_hs_code": (
        "Search HS and Japanese statistical codes for chemicals (chapters 28, 29 and 38) "
        "by Japanese or English text. Candidates only, not a ruling.",
        _schema({"text": {"type": "string"}, "as_of": _DATE,
                 "direction": {"type": "string", "enum": ["import", "export"]}},
                ["text", "as_of"]),
        _search_hs_code,
    ),
    "lookup_un_number": (
        "Look up a UN number for dangerous goods in the US 49 CFR table or Japan's air or "
        "sea list. IMDG and IATA are not covered. For jp_air and jp_ship, as_of (the date of "
        "carriage) picks the edition, the answer states the days it applies, and a date no "
        "bundled edition covers is an error.",
        _schema({"number": {"type": "string", "description": "Four digits, such as 1090"},
                 "rules": {"type": "string", "enum": ["us49", "jp_air", "jp_ship"]},
                 "as_of": {"type": "string",
                           "description": "Date of carriage, YYYY-MM-DD; jp_air and jp_ship only"}},
                ["number"]),
        _lookup_un_number,
    ),
}


class _RpcError(Exception):
    def __init__(self, code: int, message: str) -> None:
        super().__init__(message)
        self.code = code


def _version() -> str:
    from importlib.metadata import PackageNotFoundError, version
    try:
        return version("chemilva")
    except PackageNotFoundError:
        return "0"


def _call(params: dict[str, Any]) -> dict[str, Any]:
    name = params.get("name")
    if not isinstance(name, str) or name not in _TOOLS:
        raise _RpcError(-32602, f"unknown tool: {name}")
    _, schema, run = _TOOLS[name]
    arguments = params.get("arguments") or {}
    if not isinstance(arguments, dict):
        raise _RpcError(-32602, "arguments must be an object")
    missing = [k for k in schema["required"] if k not in arguments]
    unknown = [k for k in arguments if k not in schema["properties"]]
    if missing or unknown:
        raise _RpcError(-32602, f"missing arguments {missing}, unknown arguments {unknown}")
    try:
        text = json.dumps(run(arguments), ensure_ascii=False)
        failed = False
    except Exception as error:  # the model should see why its input was refused
        text = str(error)
        failed = True
    return {"content": [{"type": "text", "text": text}], "isError": failed}


def _result(method: str, params: dict[str, Any]) -> dict[str, Any]:
    if method == "initialize":
        asked = params.get("protocolVersion")
        return {
            "protocolVersion": asked if asked in PROTOCOL_VERSIONS else PROTOCOL_VERSIONS[-1],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "chemilva", "version": _version()},
            "instructions": "Offline SDS, GHS, chemical regulation, HS code and dangerous goods "
                            "checks. Report sources, basis date and unconfirmed items with each "
                            "answer. No result certifies legal compliance.",
        }
    if method == "ping":
        return {}
    if method == "tools/list":
        return {"tools": [
            {"name": name, "description": description, "inputSchema": schema,
             "annotations": {"readOnlyHint": True, "openWorldHint": False}}
            for name, (description, schema, _) in _TOOLS.items()
        ]}
    if method == "tools/call":
        return _call(params)
    raise _RpcError(-32601, f"method not found: {method}")


def handle(line: str) -> str | None:
    """Answer one JSON-RPC message; ``None`` for a notification."""
    ident: Any = None
    try:
        try:
            message = json.loads(line)
        except (ValueError, RecursionError):
            raise _RpcError(-32700, "parse error") from None
        if not isinstance(message, dict) or not isinstance(message.get("method"), str):
            raise _RpcError(-32600, "invalid request")
        if "id" not in message:
            return None
        ident = message["id"]
        params = message.get("params") or {}
        if not isinstance(params, dict):
            raise _RpcError(-32602, "params must be an object")
        reply = {"jsonrpc": "2.0", "id": ident, "result": _result(message["method"], params)}
    except _RpcError as error:
        reply = {"jsonrpc": "2.0", "id": ident,
                 "error": {"code": error.code, "message": str(error)}}
    return json.dumps(reply, ensure_ascii=False)


def serve(source: IO[bytes], sink: IO[bytes]) -> None:
    """Read newline-delimited messages until end of input."""
    while True:
        raw = source.readline(MAX_MESSAGE_BYTES + 1)
        if not raw:
            return
        if len(raw) > MAX_MESSAGE_BYTES:
            while raw and not raw.endswith(b"\n"):
                raw = source.readline(MAX_MESSAGE_BYTES)
            answer: str | None = json.dumps({"jsonrpc": "2.0", "id": None, "error": {
                "code": -32600, "message": "message too large"}})
        elif not raw.strip():
            continue
        else:
            answer = handle(raw.decode("utf-8", errors="replace"))
        if answer is not None:
            sink.write(answer.encode("utf-8") + b"\n")
            sink.flush()


def main() -> None:
    if len(sys.argv) > 1:
        print("chemilva-mcp: an MCP server on stdin/stdout; it takes no arguments")
        return
    serve(sys.stdin.buffer, sys.stdout.buffer)
