# Formal methods (Lean 4 and TLA+)

Status: **experimental**. Nothing here is part of the Cargo workspace, a
required CI check or a shipped package.

| Project | What it covers |
| --- | --- |
| [classify](classify/lean) | Lean 4: outward rounding of nested shares (`composition.rs`), and a counterexample showing that two endpoints do not decide the acute toxicity category of an incomplete mixture |
| [tla](tla/README.md) | TLA+: publishing a release to crates.io, PyPI and npm |

## What "proved" means here

A Lean theorem is about a **model** of an algorithm written in Lean, not about
the Rust code. No entry claims that the Rust implementation is proved. The
Rust output is not yet compared with the models; that is the next step.

## Findings so far

- **Acute toxicity, incomplete mixtures.** `chemilva-classify` decides a
  concentration range by evaluating the lower and the upper end only.
  With an unknown share above 10 %, the formula's numerator changes, so the
  result is not monotone in the concentrations and a point between the ends
  can give another category. Example (oral, `complete: false`):
  A, ATE 140, 10–20 %; B, ATE 100000, 20–40 %. The engine says category 4;
  A 20 % with B 20 % is category 3. `Classify/Acute.lean` proves the numbers.
  **Not fixed in this change.**
- **Release procedure.** npm now compares the published `gitHead` before skipping a version; PyPI is still open. See [tla/README.md](tla/README.md).

## Running

```bash
# Lean (4.29.1, see formal/classify/lean/lean-toolchain)
cd formal/classify/lean && lake build
# TLA+ (Java)
formal/tla/run.sh
```
