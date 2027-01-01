#!/usr/bin/env python3
"""Check that Rust (the CLI), Python, the MCP server and WebAssembly answer alike.

    check_chemilva_cross_parity.py <chemilva binary> <wasm pkg directory>

Run with a Python that has the chemilva wheel installed; node must be on PATH.
The same input goes through each interface and the JSON must be equal: only the
order of object keys is ignored, and 1 and 1.0 differ.
"""
import json
import subprocess
import sys
from pathlib import Path

from chemilva import classify, sds, transport

ROOT = Path(__file__).resolve().parents[2]
INPUTS = ROOT / "tests/chemilva/inputs"
HELPER = Path(__file__).with_name("cross_parity_wasm.mjs")


def load(name):
    return json.loads((INPUTS / name).read_text(encoding="utf-8"))


def ranged(n, complete):
    """Ingredients with concentration ranges, so that the search is compared too."""
    high = (200 if complete else 98) / n
    return {"id": "ranged", "complete": complete, "components": [
        {"id": f"c{i}", "basis": "mass_percent", "classifications": {},
         "concentration": {"min": "0", "max": f"{high:.3f}"}, "ate": {"oral": 100 * (i + 1)}}
        for i in range(n)]}


def cases():
    """(name, cli (argv, request), python thunk, mcp (tool, arguments) or None, wasm (fn, args))."""
    mixtures = [("synthetic", load("synthetic-classify.json")), ("ranged-complete", ranged(8, True)),
                ("ranged-incomplete", ranged(8, False)), ("ranged-over-limit", ranged(15, False))]
    for name, mixture in mixtures:
        for book in ("clp", "jis"):
            yield (f"classify/{name}/{book}",
                   (["classify", "-", "--rule-book", book], mixture),
                   lambda m=mixture, b=book: classify.classify(m, rule_book=b),
                   ("classify_ghs_mixture", {"mixture": mixture, "rule_book": book}),
                   ("classify_mixture_json", [json.dumps(mixture), book]))
    held = ranged(3, False)
    held["components"] = [{"id": "acid", "basis": "mass_percent", "concentration": {"min": "3", "max": "8"},
                           "classifications": {"skin_corrosion_irritation": "Category 1A"}},
                          {"id": "water", "basis": "mass_percent", "concentration": {"min": "92", "max": "97"},
                           "classifications": {"skin_corrosion_irritation": "Not classified"}}]
    yield ("classify/explained",
           (["classify", "-", "--explain"], held),
           lambda: classify.classify(held, explain=True),
           ("classify_ghs_mixture", {"mixture": held, "explain": True}),
           ("classify_mixture_explained_json", [json.dumps(held), "clp"]))
    document = load("synthetic-sds.json")
    incomplete = dict(document, sections=document["sections"][:-1])
    for name, value in (("ok", document), ("missing-section", incomplete)):
        yield (f"sds/{name}",
               (["sds", "-", "--detailed"], value),
               lambda d=value: sds.validate_detailed(d),
               ("validate_sds", {"document": value}),
               ("sds_validate_detailed_json", [json.dumps(value, ensure_ascii=False)]))
    for rules, wasm, day in (("us49", "us49_transport_json", None), ("jp_air", "jp_air_transport_json", None),
                             ("jp_ship", "jp_ship_transport_json", None),
                             ("jp_ship", "jp_ship_transport_json", "2026-12-31"),
                             ("jp_air", "jp_air_transport_json", "2027-01-01")):
        request = {"op": "lookup", "number": "1090", **({"as_of": day} if day else {})}
        yield (f"un/{rules}/{day or 'newest'}",
               (["transport", "-", "--rules", rules.replace("_", "-")], request),
               lambda r=request, f=getattr(transport, rules): f(r),
               ("lookup_un_number", {"number": "1090", "rules": rules, **({"as_of": day} if day else {})}),
               (wasm, [json.dumps(request)]))


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True)


def cli(binary, argv, request):
    done = subprocess.run([binary, *argv], input=json.dumps(request, ensure_ascii=False).encode(),
                          capture_output=True, timeout=120)
    # `sds --detailed` exits 1 for failed and 3 for needs_review, with a report.
    if done.returncode not in (0, 1, 3) or not done.stdout.strip():
        sys.exit(f"{binary} {argv}: exit {done.returncode}: {done.stderr.decode()}")
    return json.loads(done.stdout)


def mcp(calls):
    """Each call through a real server on stdin and stdout."""
    messages = "".join(json.dumps({"jsonrpc": "2.0", "id": i, "method": "tools/call",
                                   "params": {"name": name, "arguments": arguments}}) + "\n"
                       for i, (name, arguments) in enumerate(calls))
    done = subprocess.run([sys.executable, "-c", "from chemilva.mcp import main; main()"],
                          input=messages.encode(), capture_output=True, timeout=300, check=True)
    replies = {r["id"]: r for r in map(json.loads, done.stdout.decode().splitlines())}
    out = []
    for i, (name, _) in enumerate(calls):
        result = replies[i].get("result")
        if result is None or result["isError"]:
            sys.exit(f"MCP {name}: {replies[i]}")
        out.append(json.loads(result["content"][0]["text"]))
    return out


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    binary, pkg = sys.argv[1], sys.argv[2]
    all_cases = list(cases())
    through_mcp = mcp([c[3] for c in all_cases])
    calls = [{"fn": fn, "args": args} for *_, (fn, args) in all_cases]
    done = subprocess.run(["node", str(HELPER), pkg], input=json.dumps(calls).encode(),
                          capture_output=True, timeout=300)
    if done.returncode:
        sys.exit(f"wasm: {done.stderr.decode()}")
    through_wasm = [json.loads(text) for text in json.loads(done.stdout)]
    differences = []
    for (name, (argv, request), python, _, _), from_mcp, from_wasm in zip(all_cases, through_mcp, through_wasm):
        expected = canonical(cli(binary, argv, request))
        for interface, value in (("python", python()), ("mcp", from_mcp), ("wasm", from_wasm)):
            if canonical(value) != expected:
                differences.append(f"{name}: {interface} differs from the command line")
    if differences:
        sys.exit("\n".join(differences))
    print(f"{len(all_cases)} cases: command line, Python, MCP and WebAssembly agree")


if __name__ == "__main__":
    main()
