use chemilva_sds::*;

fn run(text: &str) -> Extraction {
    extract(&lines_from_text(text), None).unwrap()
}

/// Every non-empty line of the section is in exactly one place.
fn assert_accounted(text: &str, x: &Extraction) {
    let lines = lines_from_text(text);
    let span = x.section.unwrap();
    let mut seen = Vec::new();
    for c in &x.components {
        for s in &c.sources {
            if !seen.contains(&s.index) {
                seen.push(s.index);
            }
        }
    }
    seen.extend(x.recognised.iter().chain(&x.unread).map(|l| l.index));
    seen.sort_unstable();
    let wanted: Vec<usize> = (span.first..=span.last)
        .filter(|&i| !lines[i].text.trim().is_empty())
        .collect();
    assert_eq!(seen, wanted, "{text}");
}

fn bounds(c: &Extracted) -> (Option<&str>, Option<&str>, AmountUnit) {
    let b = c.concentration.bounds.as_ref().expect("bounds");
    (b.min.as_deref(), b.max.as_deref(), b.unit)
}

#[test]
fn table_with_captioned_unit() {
    let text = "3. COMPOSITION AND INFORMATION ON INGREDIENTS\n\
        Component            CAS Number     EC Number      Concentration (% w/w)\n\
        Nitric acid          7697-37-2      231-714-2      14\n\
        Dysprosium nitrate   10143-38-1     233-410-5      2.1\n\
        Water                7732-18-5      231-791-2      >77\n\
        4. FIRST AID MEASURES\n";
    let x = run(text);
    assert_eq!(x.status, ExtractionStatus::Complete, "{x:?}");
    assert_eq!(x.components.len(), 3);
    assert_eq!(x.components[0].name, "Nitric acid");
    assert_eq!(
        bounds(&x.components[0]),
        (Some("14"), Some("14"), AmountUnit::MassPercent)
    );
    let water = x.components[2].concentration.bounds.as_ref().unwrap();
    assert_eq!(
        (water.min.as_deref(), water.max.as_deref()),
        (Some("77"), None)
    );
    assert!(!water.min_inclusive);
    assert_accounted(text, &x);
    let draft = x.draft();
    assert_eq!(draft.components.len(), 3);
    assert_eq!(draft.widened, ["c3"]);
}

#[test]
fn japanese_form_and_table() {
    let text = "3．組成及び成分情報\n単一製品・混合物の区別：混合物\n\
        化学名又は一般名  トルエン\nCAS番号  108-88-3\n濃度又は濃度範囲  99%以上\n分子式  C7H8\n官報公示整理番号（化審法）  (3)-2\n\
        4．応急措置\n";
    let x = run(text);
    assert_eq!(x.components.len(), 1, "{x:?}");
    let c = &x.components[0];
    assert_eq!(
        (c.name.as_str(), c.cas.value.as_deref()),
        ("トルエン", Some("108-88-3"))
    );
    assert_eq!(bounds(c), (Some("99"), None, AmountUnit::Percent));
    assert_eq!(x.status, ExtractionStatus::Complete, "{x:?}");
    assert_accounted(text, &x);

    let text = "3. 組成及び成分情報\n成分名\t含有量(質量%)\tCAS番号\nエタノール\t10～20\t64-17-5\n添加剤A\t営業秘密\t非公開\n水\t残部\t7732-18-5\n4. 応急措置";
    let x = run(text);
    assert_eq!(x.components.len(), 3, "{x:?}");
    assert_eq!(
        bounds(&x.components[0]),
        (Some("10"), Some("20"), AmountUnit::MassPercent)
    );
    assert_eq!(x.components[1].cas.state, CasState::Withheld);
    assert_eq!(
        x.components[2].concentration.state,
        ConcentrationState::Balance
    );
    assert!(x.components[2].concentration.bounds.is_none());
    assert_eq!(x.status, ExtractionStatus::NeedsReview);
    assert_accounted(text, &x);
}

#[test]
fn chinese_and_korean_headings() {
    for (text, language) in [
        (
            "第3部分 成分/组成信息\n组分\tCAS号\t含量\n甲苯\t108-88-3\t≥99%\n第4部分 急救措施",
            "zh",
        ),
        (
            "3. 구성성분의 명칭 및 함유량\n화학물질명\tCAS번호\t함유량(%)\n톨루엔\t108-88-3\t10~20\n4. 응급조치 요령",
            "ko",
        ),
    ] {
        let x = run(text);
        assert_eq!(x.language, Some(language));
        assert_eq!(x.components.len(), 1, "{x:?}");
        assert_accounted(text, &x);
    }
}

#[test]
fn nothing_is_dropped_or_guessed() {
    let text = "3. Composition/information on ingredients\n\
        Toluene  108-88-4  10 %\n\
        A and B  67-64-1 / 64-17-5  30 %\n\
        This paragraph mentions that the product may hold other things.\n\
        Secret polymer  trade secret  1-5 %\n\
        4. First aid measures";
    let x = run(text);
    assert_eq!(x.status, ExtractionStatus::NeedsReview);
    assert_eq!(x.components[0].cas.state, CasState::Invalid);
    assert_eq!(x.components[0].cas.value.as_deref(), Some("108-88-4"));
    assert_eq!(
        x.components[1].concentration.state,
        ConcentrationState::Ambiguous
    );
    assert_eq!(x.components[3].cas.state, CasState::Withheld);
    assert_eq!(x.unread.len(), 1);
    assert_accounted(text, &x);
    assert!(x.draft().components.is_empty());
}

#[test]
fn wrapped_name_and_amount() {
    let text = "3. Composition and information on ingredients\n\
        Ethylene glycol monobutyl ether\n\
        111-76-2  5-10 %\n\
        Acetone  67-64-1\n\
        1 - 3 %\n\
        4. First aid measures";
    let x = run(text);
    assert_eq!(x.components[0].name, "Ethylene glycol monobutyl ether");
    assert_eq!(
        bounds(&x.components[1]),
        (Some("1"), Some("3"), AmountUnit::Percent)
    );
    assert_accounted(text, &x);
}

#[test]
fn no_section_is_not_complete() {
    let x = run("1. Identification\nToluene 108-88-3 99 %");
    assert_eq!(x.status, ExtractionStatus::NoComposition);
    let x = run("3. Composition/information on ingredients\nToluene\t108-88-3\t99 wt%");
    assert_eq!(x.status, ExtractionStatus::NeedsReview);
    assert_eq!(x.reasons, ["section_end_not_found"]);
}

#[test]
fn identity_against_the_lists() {
    let day: chemilva_regulatory::Date = "2027-01-01".parse().unwrap();
    let text =
        "3. 組成及び成分情報\nトルエン\t108-88-3\t99 wt%\nベンゼン\t108-88-3\t1 wt%\n4. 応急措置";
    let x = extract(&lines_from_text(text), Some(&day)).unwrap();
    assert_eq!(
        x.components[0].identity.as_ref().unwrap().status,
        IdentityStatus::Consistent
    );
    assert!(x.components[1].reasons.contains(&"identity_conflict"));
}

#[test]
fn json_entry_point() {
    let out = extract_json(r#"{"text":"3. Composition/information on ingredients\nToluene\t108-88-3\t99 wt%\n4. First aid measures"}"#, None).unwrap();
    assert!(
        out.contains(r#""status":"complete""#) && out.contains(r#""draft""#),
        "{out}"
    );
    assert!(extract_json("{}", None).is_err());
}

fn section(rows: &str) -> Extraction {
    run(&format!(
        "3. Composition/information on ingredients\n{rows}\n4. First aid measures\n"
    ))
}

fn stated(c: &Extracted) -> Option<(Option<&str>, Option<&str>)> {
    (c.concentration.state == ConcentrationState::Stated).then(|| {
        let b = bounds(c);
        (b.0, b.1)
    })
}

#[test]
fn a_number_beside_words_is_not_an_amount() {
    for rows in [
        "Component  CAS No.  Concentration (%)\nToluene  108-88-3  Asp. Tox. 1",
        "Component  CAS No.  Concentration (%)\nToluene  108-88-3  01-2119471310-51",
        "Component  CAS No.  Concentration (%)\nToluene  108-88-3  2-(8)-319",
        "Toluene  108-88-3  C ≥ 3%",
    ] {
        assert_eq!(stated(&section(rows).components[0]), None, "{rows}");
    }
}

#[test]
fn a_gazette_number_is_not_a_range() {
    let x = section("成分  含有量(%)  CAS番号  化審法番号\nブタン  10  106-97-8  2-4");
    assert_eq!(stated(&x.components[0]), Some((Some("10"), Some("10"))));
    // Alone on its row it is the amount.
    let x = section("成分  含有量(%)  CAS番号  化審法番号\n水  1-5  7732-18-5");
    assert_eq!(stated(&x.components[0]), Some((Some("1"), Some("5"))));
}

#[test]
fn decimal_commas() {
    let x = section("Toluene  108-88-3  0,1- < 1 %");
    assert_eq!(stated(&x.components[0]), Some((Some("0.1"), Some("1"))));
    let x = section("Component  CAS No.  % (w/w)\nToluene  108-88-3  1 - 2,9");
    assert_eq!(stated(&x.components[0]), Some((Some("1"), Some("2.9"))));
}

#[test]
fn a_range_cut_by_the_line_end() {
    let x = section("10% ~  Carbon black  1333-86-4\n15%  EC: 215-609-9");
    assert_eq!(x.components.len(), 1);
    assert_eq!(stated(&x.components[0]), Some((Some("10"), Some("15"))));
    // Without the other end, a person reads it.
    for rows in ["10% ~  Carbon black  1333-86-4", "Toluene  108-88-3  1≧"] {
        let x = section(rows);
        assert_eq!(
            x.components[0].concentration.state,
            ConcentrationState::Ambiguous,
            "{rows}"
        );
    }
}
