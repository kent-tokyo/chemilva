//! The share of a share, as the model in `formal/classify` describes it
//! (`ofLo` rounds down, `ofHi` rounds up). Each case is a line `a b c d lo hi`
//! in units of 1e-9 percent: an item at [a, b] of the product holding a
//! substance at [c, d] of the item, and the interval the engine reports.
//!
//! The test checks the model's formula and that the interval contains the
//! exact product. With `FORMAL_CASES=<file>` it also writes the cases, so
//! that `formal/classify/run.sh` can check them in Lean.
use chemilva_regulatory::composition::Composition;
use serde_json::json;
use std::io::Write;

const SCALE: u128 = 1_000_000_000;
const FULL: u128 = 100 * SCALE;

fn decimal(units: u128) -> String {
    format!("{}.{:09}", units / SCALE, units % SCALE)
}

fn interval(lo: u128, hi: u128) -> serde_json::Value {
    json!({"min": decimal(lo), "max": decimal(hi)})
}

fn engine(a: u128, b: u128, c: u128, d: u128) -> (u128, u128) {
    let input = json!({
        "product": "p",
        "items": [
            {"id": "p", "basis": "mass_percent", "lines": [
                {"component": {"kind": "item", "id": "q"}, "percent": interval(a, b)}]},
            {"id": "q", "basis": "mass_percent", "lines": [
                {"component": {"kind": "cas", "cas": "71-43-2"}, "percent": interval(c, d)}]},
        ]
    });
    let expansion = Composition::from_json(&input.to_string())
        .unwrap()
        .expand()
        .unwrap();
    let path = &expansion.substances[0].share.paths[0];
    (
        u128::from(path.interval.min.units()),
        u128::from(path.interval.max.units()),
    )
}

/// A fixed pseudo-random sequence, so that the cases are the same every run.
fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 11
}

fn value(state: &mut u64) -> u128 {
    let r = u128::from(next(state));
    match r % 4 {
        0 => r % 1000,          // tiny
        1 => FULL - r % 1000,   // just below 100 %
        2 => r % FULL,          // anywhere
        _ => (r % 101) * SCALE, // whole percent
    }
}

#[test]
fn nested_shares_match_the_model_and_contain_the_product() {
    let mut out = std::env::var("FORMAL_CASES")
        .ok()
        .map(|p| std::fs::File::create(p).unwrap());
    let mut state = 20261230u64;
    for _ in 0..400 {
        let mut x = [
            value(&mut state),
            value(&mut state),
            value(&mut state),
            value(&mut state),
        ];
        if x[0] > x[1] {
            x.swap(0, 1);
        }
        if x[2] > x[3] {
            x.swap(2, 3);
        }
        let [a, b, c, d] = x;
        let (lo, hi) = engine(a, b, c, d);
        // The model: lower end rounded down, upper end rounded up
        // (`(x + F - 1) / F` in Lean, which is `div_ceil`).
        assert_eq!(lo, a * c / FULL, "{x:?}");
        assert_eq!(hi, (b * d).div_ceil(FULL), "{x:?}");
        // The exact product lies inside, at every corner.
        for w in [a, b] {
            for p in [c, d] {
                assert!(FULL * lo <= w * p && w * p <= FULL * hi, "{x:?}");
            }
        }
        if let Some(file) = out.as_mut() {
            writeln!(file, "{a} {b} {c} {d} {lo} {hi}").unwrap();
        }
    }
}
