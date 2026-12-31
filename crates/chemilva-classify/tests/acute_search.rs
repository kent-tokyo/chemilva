//! Acute toxicity of mixtures whose concentrations are ranges: the search over
//! the ranges (corners of the feasible region, 100 % limit, unknown share 10 %).
use chemilva_classify::{Mixture, Outcome, Reason, RuleBook, Verdict, classify};
use serde_json::{Value, json};

/// An ingredient with an oral ATE, or (`None`) with no data at all.
fn part(id: &str, min: &str, max: &str, ate: Option<f64>) -> Value {
    let mut c = json!({"id": id, "concentration": {"min": min, "max": max},
                       "basis": "mass_percent", "classifications": {}});
    if let Some(v) = ate {
        c["ate"] = json!({ "oral": v });
    }
    c
}

fn mixture(complete: bool, components: Vec<Value>) -> Mixture {
    serde_json::from_value(json!({"id": "m", "complete": complete, "components": components}))
        .unwrap()
}

fn oral(m: &Mixture) -> Outcome {
    classify(m, RuleBook::Clp)
        .unwrap()
        .outcomes
        .into_iter()
        .find(|o| o.endpoint == "acute_toxicity_oral")
        .unwrap()
}

#[test]
fn a_complete_mixture_adds_up_to_exactly_100_percent() {
    // Both ATE 140 and the whole mixture is these two: the ATE of the mixture is
    // 140 (category 3) however the 100 % are shared. The corners 20/20 and 80/80
    // add up to 40 % and 160 % and are not compositions of the mixture.
    let m = mixture(
        true,
        vec![
            part("a", "20", "80", Some(140.0)),
            part("b", "20", "80", Some(140.0)),
        ],
    );
    let o = oral(&m);
    assert_eq!(
        o.verdict,
        Verdict::Classified {
            category: "3".into()
        }
    );
    let s = o.search.expect("ranges were searched");
    assert_eq!(s.ranged_components, 2);
    assert!(s.total_limited && !s.limit_reached && s.points_evaluated > 0);
}

#[test]
fn the_100_percent_limit_only_cuts_the_search_when_it_can_bind() {
    // Maximum concentrations add up to 90 %: the limit can never be reached.
    let m = mixture(
        false,
        vec![
            part("a", "10", "50", Some(140.0)),
            part("b", "10", "40", Some(1.0e5)),
        ],
    );
    assert!(!oral(&m).search.unwrap().total_limited);
    // 110 %: it can.
    let m = mixture(
        false,
        vec![
            part("a", "10", "60", Some(140.0)),
            part("b", "10", "50", Some(1.0e5)),
        ],
    );
    assert!(oral(&m).search.unwrap().total_limited);
}

#[test]
fn a_point_concentration_reports_no_search() {
    let m = mixture(true, vec![part("a", "100", "100", Some(140.0))]);
    let o = oral(&m);
    assert!(o.search.is_none());
    let json = serde_json::to_value(&o).unwrap();
    assert!(json.get("search").is_none());
}

#[test]
fn a_straddle_says_how_it_was_searched() {
    let m = mixture(
        false,
        vec![
            part("a", "10", "20", Some(140.0)),
            part("b", "20", "40", Some(100000.0)),
        ],
    );
    let o = oral(&m);
    let Verdict::Undetermined {
        reason: Reason::Straddles,
        detail,
        at_lower,
        at_upper,
    } = &o.verdict
    else {
        panic!("unexpected {:?}", o.verdict)
    };
    // The mildest and the most severe result in the ranges.
    assert_eq!(at_lower.as_deref(), Some("4"));
    assert_eq!(at_upper.as_deref(), Some("3"));
    let s = o.search.unwrap();
    assert!(detail.contains("2 ranged components"));
    assert!(detail.contains(&format!("{} compositions", s.points_evaluated)));
    assert!(
        o.limitations
            .iter()
            .any(|l| l.contains("searched at the corners"))
    );
}

fn many(n: usize) -> Mixture {
    // n ingredients of 0 to 7 %: at most 98 % in all (incomplete).
    let components = (0..n)
        .map(|i| part(&format!("c{i}"), "0", "7", Some(100.0)))
        .collect();
    mixture(false, components)
}

#[test]
fn fourteen_ranged_components_are_searched() {
    let o = oral(&many(14));
    assert!(
        !matches!(
            o.verdict,
            Verdict::Undetermined {
                reason: Reason::MissingInput,
                ..
            }
        ),
        "{:?}",
        o.verdict
    );
    let s = o.search.unwrap();
    assert_eq!(s.ranged_components, 14);
    assert!(!s.limit_reached);
}

#[test]
fn fifteen_ranged_components_are_refused_with_the_count() {
    let o = oral(&many(15));
    match &o.verdict {
        Verdict::Undetermined {
            reason: Reason::MissingInput,
            detail,
            ..
        } => assert!(detail.contains("15 components"), "{detail}"),
        other => panic!("unexpected {other:?}"),
    }
    let s = o.search.unwrap();
    assert!(s.limit_reached);
    assert_eq!(s.points_evaluated, 0);
}

/// (category 1 to 4, or 5 for none) of an outcome, or the span of a straddle.
fn span(o: &Outcome) -> Option<(u32, u32)> {
    let n = |c: &Option<String>| c.as_deref().map_or(5, |c| c.parse().unwrap());
    match &o.verdict {
        Verdict::Classified { category } => {
            let c = category.parse().unwrap();
            Some((c, c))
        }
        Verdict::NotClassified => Some((5, 5)),
        Verdict::Undetermined {
            reason: Reason::Straddles,
            at_lower,
            at_upper,
            ..
        } => Some((n(at_upper), n(at_lower))),
        // No category can be reached but part of the mixture is unknown.
        Verdict::Undetermined {
            reason: Reason::UnknownComponents,
            ..
        } => Some((5, 5)),
        _ => None,
    }
}

/// Every composition inside the ranges that adds up to at most 100 % (exactly
/// 100 % when complete), taken on a grid of 10 % and at the ends, has a result
/// inside the span the search reports.
#[test]
fn no_composition_in_the_ranges_is_outside_the_reported_span() {
    // (complete, [(min, max, ATE)]); no ATE means no data: an unknown ingredient.
    type Case = (bool, Vec<(u32, u32, Option<f64>)>);
    let cases: Vec<Case> = vec![
        (false, vec![(10, 20, Some(140.0)), (20, 40, Some(1.0e5))]),
        (
            false,
            vec![(5, 50, Some(140.0)), (0, 10, Some(1.0e5)), (0, 30, None)],
        ),
        (
            true,
            vec![
                (0, 60, Some(200.0)),
                (10, 70, Some(5.0e4)),
                (5, 40, None),
                (0, 50, Some(1.0e12)),
            ],
        ),
        (
            false,
            vec![
                (10, 60, Some(100.0)),
                (10, 60, Some(1000.0)),
                (10, 60, Some(1.0e5)),
            ],
        ),
        (
            true,
            vec![(20, 80, Some(140.0)), (20, 80, Some(2.0e3)), (0, 30, None)],
        ),
    ];
    for (complete, parts) in cases {
        let build = |values: &[(u32, u32)]| {
            mixture(
                complete,
                parts
                    .iter()
                    .zip(values)
                    .enumerate()
                    .map(|(i, ((_, _, ate), (lo, hi)))| {
                        part(&format!("c{i}"), &lo.to_string(), &hi.to_string(), *ate)
                    })
                    .collect(),
            )
        };
        let ranges: Vec<(u32, u32)> = parts.iter().map(|(a, b, _)| (*a, *b)).collect();
        let o = oral(&build(&ranges));
        let (severe, mild) = span(&o).unwrap_or_else(|| panic!("{:?}", o.verdict));
        let grid = |lo: u32, hi: u32| -> Vec<u32> {
            let mut v: Vec<u32> = (lo..=hi).step_by(10).collect();
            if v.last() != Some(&hi) {
                v.push(hi);
            }
            v
        };
        let mut sampled = 0;
        let mut at = vec![0u32; parts.len()];
        let axes: Vec<Vec<u32>> = ranges.iter().map(|(a, b)| grid(*a, *b)).collect();
        let mut index = vec![0usize; parts.len()];
        loop {
            for (i, ax) in axes.iter().enumerate() {
                at[i] = ax[index[i]];
            }
            let values: Vec<(u32, u32)> = at.iter().map(|v| (*v, *v)).collect();
            // Compositions that cannot exist are refused by the input checks.
            if let Ok(report) = classify(&build(&values), RuleBook::Clp) {
                let point = report
                    .outcomes
                    .into_iter()
                    .find(|o| o.endpoint == "acute_toxicity_oral")
                    .unwrap();
                let (c, _) = span(&point).unwrap();
                sampled += 1;
                assert!(
                    severe <= c && c <= mild,
                    "complete={complete} at {at:?}: category {c} outside {severe}..{mild}"
                );
            }
            let mut d = 0;
            while d < index.len() {
                index[d] += 1;
                if index[d] < axes[d].len() {
                    break;
                }
                index[d] = 0;
                d += 1;
            }
            if d == index.len() {
                break;
            }
        }
        assert!(sampled > 0, "no feasible sample for {parts:?}");
    }
}

/// The mixture of `benches/acute.rs`: `n` ingredients with an oral ATE, 0 to
/// 98/n % each (incomplete) or 0 to 200/n % (complete, cut by the 100 % plane).
fn benchmark_mixture(n: usize, complete: bool) -> Mixture {
    let hi = if complete { 200.0 } else { 98.0 } / n as f64;
    let components = (0..n)
        .map(|i| {
            part(
                &format!("c{i}"),
                "0",
                &format!("{hi:.3}"),
                Some(100.0 * (i + 1) as f64),
            )
        })
        .collect();
    mixture(complete, components)
}

/// The number of compositions evaluated does not depend on the machine, so a
/// change in it shows that the search has changed.
#[test]
fn the_size_of_the_search_is_pinned_by_the_number_of_ranges() {
    let points = |n, complete| {
        oral(&benchmark_mixture(n, complete))
            .search
            .unwrap()
            .points_evaluated
    };
    for (n, incomplete, complete) in [
        (2, 6, 6),
        (5, 37, 30),
        (8, 264, 630),
        (12, 4108, 5544),
        (14, 16566, 24024),
    ] {
        assert_eq!(
            (points(n, false), points(n, true)),
            (incomplete, complete),
            "{n} ranged components"
        );
    }
}

/// Two more ranged components make four times the corners. A generous limit on
/// the growth of the time (not on the time itself) catches a search that became
/// a different order of work, without depending on how fast the machine is.
#[test]
fn the_time_grows_with_the_corners_of_the_ranges() {
    let time = |n| {
        let m = benchmark_mixture(n, true);
        (0..5)
            .map(|_| {
                let start = std::time::Instant::now();
                std::hint::black_box(oral(std::hint::black_box(&m)));
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    let (small, large) = (time(10), time(14));
    // 16 times the corners and more edges; 100 times would be another algorithm.
    assert!(
        large < small * 100,
        "10 ranges {small:?}, 14 ranges {large:?}"
    );
}
