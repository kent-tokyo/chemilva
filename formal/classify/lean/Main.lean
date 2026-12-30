import Classify

/-!
Reads lines `a b c d lo hi` (units of 1e-9 percent) written by
`crates/chemilva-regulatory/tests/formal_cases.rs` and checks them against the
Lean model: `lo = ofLo`, `hi = ofHi`, and the exact products at the corners lie
inside `[lo, hi]` (the statement of `Classify.of_contains`, evaluated).
-/

open Classify

def full : Nat := 100 * 1000000000

def checkLine (line : String) : Except String Unit := do
  match (line.splitOn " ").map String.toNat? with
  | [some a, some b, some c, some d, some lo, some hi] =>
    unless lo == ofLo full a c && hi == ofHi full b d do
      throw s!"model differs: {line}"
    for w in [a, b] do
      for p in [c, d] do
        unless full * lo ≤ w * p && w * p ≤ full * hi do
          throw s!"product outside the interval: {line}"
  | _ => throw s!"unreadable case: {line}"

def main : IO UInt32 := do
  let input ← (← IO.getStdin).readToEnd
  let lines := (input.splitOn "\n").filter (· ≠ "")
  for line in lines do
    match checkLine line with
    | .ok () => pure ()
    | .error message =>
      IO.eprintln message
      return 1
  IO.println s!"{lines.length} cases agree with the Lean model"
  return 0
