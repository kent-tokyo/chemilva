# Formal methods (Lean 4 and TLA+)

Status: **experimental**. Nothing here is part of the Cargo workspace, a
required CI check or a shipped package.

| Project | What it covers |
| --- | --- |
| [classify](classify/lean) | Lean 4: outward rounding of nested shares (`composition.rs`), and a counterexample showing that two endpoints do not decide the acute toxicity category of an incomplete mixture, and a proof that a range search needs at most one free ingredient per slope class (`Search.lean`), and that the remaining ones can be moved onto the limits of the sum and of the unknown share (`Pin.lean`) |
| [tla](tla/README.md) | TLA+: publishing a release to crates.io, PyPI and npm |

## What "proved" means here

A Lean theorem is about a **model** of an algorithm written in Lean, not about
the Rust code. No entry claims that the Rust implementation is proved. The
Rust output is compared with a model only where a project says so: `classify/run.sh` checks 400 generated cases of the nested-share interval of `composition.rs` against the Lean model, and a wrong value is caught.

## Findings so far

- **Acute toxicity, incomplete mixtures.** `chemilva-classify` decides a
  concentration range by evaluating the lower and the upper end only.
  With an unknown share above 10 %, the formula's numerator changes, so the
  result is not monotone in the concentrations and a point between the ends
  can give another category. Example (oral, `complete: false`):
  A, ATE 140, 10–20 %; B, ATE 100000, 20–40 %. The engine says category 4;
  A 20 % with B 20 % is category 3. `Classify/Acute.lean` proves the numbers.
  Fixed in 0.7.1.
- **Release procedure.** npm and PyPI now skip an already published version only when it is from this commit. See [tla/README.md](tla/README.md).

## Running

```bash
# Lean (4.29.1, see formal/classify/lean/lean-toolchain) and the engine against it
formal/classify/run.sh
# TLA+ (Java)
formal/tla/run.sh
```
