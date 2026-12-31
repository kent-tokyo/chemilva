import io
import json
from pathlib import Path

from chemilva import mcp

INPUTS = Path(__file__).resolve().parents[3] / "tests" / "chemilva" / "inputs"


def rpc(method, params=None, ident=1):
    return json.loads(mcp.handle(json.dumps(
        {"jsonrpc": "2.0", "id": ident, "method": method, "params": params or {}})))


def call(name, **arguments):
    result = rpc("tools/call", {"name": name, "arguments": arguments})["result"]
    return result["isError"], result["content"][0]["text"]


def test_initialize_and_list():
    init = rpc("initialize", {"protocolVersion": "2025-06-18"})["result"]
    assert init["protocolVersion"] == "2025-06-18"
    assert rpc("initialize", {"protocolVersion": "1999-01-01"})["result"]["protocolVersion"] == mcp.PROTOCOL_VERSIONS[-1]
    tools = rpc("tools/list")["result"]["tools"]
    assert len(tools) == 5
    assert all(t["annotations"]["readOnlyHint"] for t in tools)
    assert mcp.handle('{"jsonrpc":"2.0","method":"notifications/initialized"}') is None


def test_every_tool_answers():
    for law in mcp.LAWS:
        failed, text = call("check_japanese_regulation", law=law, as_of="2026-12-27", cas="71-43-2")
        assert not failed, (law, text)
    failed, text = call("check_japanese_regulation", law="jp_prtr", as_of="2026-12-27", cas="71-43-2")
    report = json.loads(text)
    assert report["status"] == "needs_review" and report["sources"]
    mixture = json.loads((INPUTS / "synthetic-classify.json").read_text(encoding="utf-8"))
    failed, text = call("classify_ghs_mixture", mixture=mixture)
    assert not failed and json.loads(text)["requires_testing"]
    document = json.loads((INPUTS / "synthetic-sds.json").read_text(encoding="utf-8"))
    failed, text = call("validate_sds", document=document)
    assert not failed and json.loads(text)["outcome"] == "needs_review"
    failed, text = call("search_hs_code", text="methanol", as_of="2026-12-28")
    assert not failed and "290511000" in text
    for rules in ("us49", "jp_air", "jp_ship"):
        failed, text = call("lookup_un_number", number="1090", rules=rules)
        assert not failed and "1090" in text, (rules, text)


def test_un_number_as_of_picks_the_edition():
    failed, text = call("lookup_un_number", number="1090", rules="jp_ship", as_of="2026-12-31")
    before = json.loads(text)
    assert not failed and before["as_of"] == "2026-12-31"
    assert before["edition"]["effective_until"] == "2026-12-31"
    failed, text = call("lookup_un_number", number="1090", rules="jp_ship", as_of="2027-01-01")
    assert not failed and json.loads(text)["edition"]["effective_from"] == "2027-01-01"
    failed, text = call("lookup_un_number", number="1090", rules="jp_air", as_of="2027-01-01")
    assert not failed and json.loads(text)["edition"]["effective_from"] == "2027-01-01"
    # Outside every bundled edition, and a table without editions: refused.
    for rules, day in (("jp_air", "2026-12-31"), ("jp_ship", "2000-01-01"), ("us49", "2027-01-01")):
        failed, text = call("lookup_un_number", number="1090", rules=rules, as_of=day)
        assert failed and "edition" in text, (rules, text)


def test_bad_input():
    failed, text = call("check_japanese_regulation", law="jp_prtr", as_of="2026-12-27")
    assert failed and text
    assert rpc("tools/call", {"name": "nope"})["error"]["code"] == -32602
    assert rpc("tools/call", {"name": "validate_sds", "arguments": {}})["error"]["code"] == -32602
    assert rpc("server/discover")["error"]["code"] == -32601
    assert json.loads(mcp.handle("{"))["error"]["code"] == -32700
    assert json.loads(mcp.handle("[1]"))["error"]["code"] == -32600


def test_stream_skips_an_oversized_message():
    sink = io.BytesIO()
    big = b"x" * (mcp.MAX_MESSAGE_BYTES * 2) + b"\n"
    mcp.serve(io.BytesIO(big + b'\n{"jsonrpc":"2.0","id":7,"method":"ping"}\n'), sink)
    first, second = sink.getvalue().decode().splitlines()
    assert json.loads(first)["error"]["message"] == "message too large"
    assert json.loads(second) == {"jsonrpc": "2.0", "id": 7, "result": {}}
