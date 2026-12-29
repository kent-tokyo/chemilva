use chemilva_regulatory::{bundled_laws, registry::Law, suggest_names};

#[test]
fn partial_names_propose_candidates_ignoring_width_case_and_kana() {
    let exact = suggest_names("ベンゼン", 5).unwrap();
    assert_eq!(exact[0].cas_numbers, ["71-43-2"]);
    assert_eq!(exact[0].names[0], "ベンゼン");
    assert!(exact[0].laws.contains(&Law::JpPrtr));
    let first = |q: &str| suggest_names(q, 1).unwrap()[0].cas_numbers.clone();
    for query in ["べんぜん", "ﾍﾞﾝｾﾞﾝ", "ベン ゼン"] {
        assert_eq!(first(query), ["71-43-2"], "{query}");
    }
    let lower = suggest_names("dichlorobenzidine", 5).unwrap();
    assert!(!lower.is_empty());
    assert_eq!(
        lower.len(),
        suggest_names("ＤＩＣＨＬＯＲＯＢＥＮＺＩＤＩＮＥ", 5)
            .unwrap()
            .len()
    );
}

#[test]
fn every_candidate_is_returned_and_groups_stay_together() {
    let all = suggest_names("キシレン", 1000).unwrap();
    assert!(all.len() > 1);
    assert!(all.iter().any(|c| c.cas_numbers.len() > 1));
    assert!(all.iter().any(|c| c.cas_numbers == ["1330-20-7"]));
    assert_eq!(suggest_names("キシレン", 2).unwrap().len(), 2);
    for c in &all {
        assert!(c.names[0].contains("キシレン"), "{:?}", c.names[0]);
    }
}

#[test]
fn no_match_is_empty_and_bad_input_is_an_error() {
    assert!(suggest_names("存在しない物質名zzz", 10).unwrap().is_empty());
    assert!(suggest_names(" - ", 10).is_err());
    assert!(suggest_names("ベンゼン", 0).is_err());
    assert!(suggest_names("ベンゼン", 1001).is_err());
}

#[test]
fn bundled_laws_name_their_periods() {
    let laws = bundled_laws().unwrap();
    let names: Vec<_> = laws.iter().map(|l| l.law).collect();
    for law in [
        Law::JpPrtr,
        Law::JpIshl,
        Law::JpIshlExposureLimit,
        Law::JpIshlCarcinogen,
        Law::JpIshlSkin,
        Law::JpPdscl,
        Law::JpCscl,
    ] {
        assert!(names.contains(&law));
    }
    assert_eq!(names.len(), 7);
    let cscl = laws.iter().find(|l| l.law == Law::JpCscl).unwrap();
    assert_eq!(cscl.editions.len(), 2);
    assert!(cscl.screen && !laws[0].screen);
}
