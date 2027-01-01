#!/usr/bin/env python3
"""Compare the speed of fixed workloads with an older revision, on one machine.

Times measured on different CI runs are not comparable, so this builds
`crates/chemilva/examples/perf.rs` against the base revision and against the
working tree, runs the two programs alternately, and compares the fastest time
of each workload. It fails when one is slower by more than the limit.

    python3 scripts/checks/check_performance.py origin/master
"""

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HARNESS = Path("crates/chemilva/examples/perf.rs")


def build(tree: Path, target: Path, out: Path) -> None:
    # The release profile without link-time optimisation, which takes minutes
    # to link and is the same for both sides.
    env = os.environ | {"CARGO_TARGET_DIR": str(target), "CARGO_PROFILE_RELEASE_LTO": "false"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "chemilva", "--features", "full", "--example", "perf"],
        cwd=tree,
        env=env,
        check=True,
    )
    shutil.copy(target / "release/examples/perf", out)


def run(program: Path, best: dict[str, int]) -> None:
    for line in subprocess.run([program], capture_output=True, text=True, check=True).stdout.split("\n"):
        if line:
            name, ns = line.split()
            best[name] = min(int(ns), best.get(name, int(ns)))


def compare(base: dict[str, int], head: dict[str, int], limit: float) -> list[str]:
    """The workloads that are slower than the base by more than `limit`."""
    print("| Workload | Base (µs) | This change (µs) | Ratio |\n| --- | --- | --- | --- |")
    slower = []
    for name, ns in head.items():
        ratio = ns / base[name]
        print(f"| {name} | {base[name] / 1000:.1f} | {ns / 1000:.1f} | {ratio:.2f} |")
        if ratio > limit:
            slower.append(name)
    return slower


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("base", help="git revision to compare with")
    parser.add_argument("--limit", type=float, default=1.3, help="highest accepted ratio")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()

    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        tree = temp / "base"
        subprocess.run(["git", "worktree", "add", "--detach", tree, args.base], cwd=ROOT, check=True)
        try:
            # The same workloads on both sides: the base gets this harness.
            (tree / HARNESS.parent).mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / HARNESS, tree / HARNESS)
            manifest = tree / "crates/chemilva/Cargo.toml"
            if 'name = "perf"' not in manifest.read_text():
                with manifest.open("a") as f:
                    f.write('\n[[example]]\nname = "perf"\nrequired-features = ["full"]\n')
            # One directory each: with a shared one, cargo takes the second
            # tree's sources for the first's and does not rebuild them.
            build(tree, ROOT / "target/perf-base", temp / "perf-base")
            build(ROOT, ROOT / "target/perf-head", temp / "perf-head")
        finally:
            subprocess.run(["git", "worktree", "remove", "--force", tree], cwd=ROOT, check=True)
        base: dict[str, int] = {}
        head: dict[str, int] = {}
        for _ in range(args.rounds):
            run(temp / "perf-base", base)
            run(temp / "perf-head", head)

    slower = compare(base, head, args.limit)
    if slower:
        print(f"slower than {args.base} by more than {args.limit}x: {', '.join(slower)}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
