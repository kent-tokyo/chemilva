#!/usr/bin/env bash
# Differential check: the interval of a share of a share, as the engine
# computes it (crates/chemilva-regulatory/tests/formal_cases.rs), against the
# Lean model in formal/classify/lean. Needs `lake` (Lean 4) and cargo.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
cases="$(mktemp)"
trap 'rm -f "$cases"' EXIT

(cd "$here/lean" && lake build)
FORMAL_CASES="$cases" cargo test --manifest-path "$root/Cargo.toml" --locked \
  -p chemilva-regulatory --test formal_cases
check="$here/lean/.lake/build/bin/classify-check"
"$check" < "$cases"

# A wrong upper end must be caught.
if sed '5s/ [0-9]*$/ 1/' "$cases" | "$check" 2>/dev/null; then
  echo "mutation not detected" >&2
  exit 1
fi
echo "mutation detected, as expected"
