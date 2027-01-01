//! Cost of the acute toxicity search against the number of ranged components.
//! Run by hand: `cargo bench -p chemilva-classify`.
use chemilva_classify::{Mixture, RuleBook, classify};
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use serde_json::json;
use std::hint::black_box;

/// `n` ingredients with an oral ATE and a concentration range. Incomplete: 0 to
/// 98/n % each, so the maximum concentrations add up to less than 100 %.
/// Complete: 0 to 200/n % each, so the 100 % plane cuts the search as well.
fn mixture(n: usize, complete: bool) -> Mixture {
    let (lo, hi) = if complete {
        (0.0, 100.0 / n as f64 * 2.0)
    } else {
        (0.0, 98.0 / n as f64)
    };
    let components: Vec<_> = (0..n)
        .map(|i| {
            json!({"id": format!("c{i}"),
                   "concentration": {"min": format!("{lo:.3}"), "max": format!("{hi:.3}")},
                   "basis": "mass_percent", "classifications": {},
                   "ate": {"oral": 100.0 * (i + 1) as f64}})
        })
        .collect();
    serde_json::from_value(json!({"id": "bench", "complete": complete, "components": components}))
        .unwrap()
}

/// `n` ingredients with single concentrations that add up to 100 %: nothing is
/// searched, the formula is evaluated once.
fn fixed(n: usize) -> Mixture {
    let components: Vec<_> = (0..n)
        .map(|i| {
            let share = format!("{:.3}", (100.0 / n as f64 * 1000.0).floor() / 1000.0);
            json!({"id": format!("c{i}"),
                   "concentration": {"min": share, "max": share},
                   "basis": "mass_percent", "classifications": {},
                   "ate": {"oral": 100.0 * (i + 1) as f64}})
        })
        .collect();
    serde_json::from_value(json!({"id": "bench", "complete": false, "components": components}))
        .unwrap()
}

fn acute(c: &mut Criterion) {
    let mut group = c.benchmark_group("acute_toxicity_ranges");
    group.sample_size(10);
    for complete in [false, true] {
        for n in [2usize, 5, 8, 10, 12, 14, 16, 20, 24] {
            let m = mixture(n, complete);
            let name = if complete { "complete" } else { "incomplete" };
            group.bench_with_input(BenchmarkId::new(name, n), &m, |b, m| {
                b.iter(|| classify(black_box(m), RuleBook::Clp).unwrap())
            });
        }
    }
    for n in [16usize, 20, 24] {
        let m = fixed(n);
        group.bench_with_input(BenchmarkId::new("single_values", n), &m, |b, m| {
            b.iter(|| classify(black_box(m), RuleBook::Clp).unwrap())
        });
    }
    group.finish();
}

criterion_group!(benches, acute);
criterion_main!(benches);
