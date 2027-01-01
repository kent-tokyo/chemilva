#!/usr/bin/env python3
"""Fail unless docs/accuracy.md and accuracy_ja.md state the figures of
validation/results/classification-accuracy.json and nist-sds-comparison.json (kept in step by hand-free
regeneration; see scripts/checks/crosscheck_go_clp)."""
import json, pathlib, sys

root = pathlib.Path(__file__).resolve().parents[2]
r = json.load(open(root / "validation/results/classification-accuracy.json"))
s, g, m = r["single"], r["ranges"], r["missing"]
need = [s["cases"], s["results"], s["agree"], s["subcategory_not_compared"], *s["known_differences"].values(),
        g["cases"], g["cases"] * g["points_per_case"], g["points_checked"], g["determinate"], g["held"], g["held_both_ends_seen"],
        g["points_known_difference"], m["variants"], m["mixtures"]]
n = json.load(open(root / "validation/results/nist-sds-comparison.json"))
need += [n["cases"], *n["skipped"].values()]
w = json.load(open(root / "validation/results/nist-sds-with-nite.json"))
percents = []
for name, mode in n["modes"].items():
    need += [mode["compared"], *mode["results"].values(), *mode["differences"].values()]
    if name == "strict":
        for part in mode["range_holds"].values():
            need += [part[k] for k in ("held_by_ranges", "settled_by_one_ingredient", "settled_by_a_group_proven",
                                      "settled_by_a_group_sampled_only", "settled_in_part_of_a_range_only",
                                      "search_limit_reached")]
            percents += [f'{part[k]:.1f}' for k in ("whole_range_percent", "whole_or_part_percent")]
    if name == "strict":  # the causes of the held results are stated for this mode
        need += [*mode["held_causes"]["all"].values(), *mode["held_causes"]["sds_names_the_class"].values()]
for mode in w["modes"].values():
    need += [*mode["results"].values()]
for mode in [*n["modes"].values(), *w["modes"].values()]:
    for part in mode["determined"].values():
        need += [part["decided"], part["asked"]]
need += [w["source"]["ingredients"], w["source"]["ingredients_with_a_record"], w["source"]["ingredients_without_annex_vi_entry"],
         w["source"]["of_those_with_a_record"], w["source"]["conflicting_cas_numbers"]]
percents += [f'{part[k]:.1f}' for mode in [*n["modes"].values(), *w["modes"].values()] for part in mode["determined"].values()
            for k in ("decided_percent", "same_when_decided_percent")]
bad = []
for name in ("accuracy.md", "accuracy_ja.md"):
    text = (root / "docs" / name).read_text()
    bad += [f"{name}: {n:,} missing" for n in need if f"{n:,}" not in text and str(n) not in text]
    bad += [f"{name}: {p} % missing" for p in percents if p not in text]
print("\n".join(bad) or "docs match the results")
sys.exit(1 if bad else 0)
