#!/usr/bin/env python3
"""Fail unless docs/accuracy.md and accuracy_ja.md state the figures of
validation/results/classification-accuracy.json and nist-sds-comparison.json (kept in step by hand-free
regeneration; see scripts/checks/crosscheck_go_clp)."""
import json, pathlib, sys

root = pathlib.Path(__file__).resolve().parents[2]
r = json.load(open(root / "validation/results/classification-accuracy.json"))
s, g, m = r["single"], r["ranges"], r["missing"]
need = [s["cases"], s["results"], s["agree"], s["subcategory_not_compared"], *s["known_differences"].values(),
        g["cases"], g["points_checked"], g["determinate"], g["held"], g["held_both_ends_seen"],
        g["points_known_difference"], m["variants"], m["mixtures"]]
n = json.load(open(root / "validation/results/nist-sds-comparison.json"))
need += [n["cases"], *n["skipped"].values()]
for mode in n["modes"].values():
    need += [mode["compared"], *mode["results"].values(), *mode["differences"].values()]
bad = []
for name in ("accuracy.md", "accuracy_ja.md"):
    text = (root / "docs" / name).read_text()
    bad += [f"{name}: {n:,} missing" for n in need if f"{n:,}" not in text and str(n) not in text]
print("\n".join(bad) or "docs match the results")
sys.exit(1 if bad else 0)
