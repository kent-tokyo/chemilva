use chemilva_ghs::{STATEMENT_LANGUAGES, Signal, sds_heading, signal_word, statement};

#[test]
fn published_wording_in_several_languages() {
    let text = |c, l| statement(c, l).unwrap();
    assert_eq!(
        text("H225", "en"),
        Some("Highly flammable liquid and vapour.")
    );
    assert_eq!(
        text("H225", "de"),
        Some("Flüssigkeit und Dampf leicht entzündbar.")
    );
    assert_eq!(text("H225", "ja"), Some("引火性の高い液体および蒸気"));
    assert_eq!(
        text("P305 + P351 + P338", "JA"),
        text("P305+P351+P338", "ja")
    );
    assert!(
        text("P305+P351+P338", "fr")
            .unwrap()
            .starts_with("EN CAS DE CONTACT")
    );
    assert!(text("EUH066", "es").is_some());
    assert_eq!(text("H225", "ko"), Some("고인화성 액체 및 증기"));
    assert_eq!(text("H225", "zh-TW"), Some("高度易燃液體和蒸氣"));
    // Taiwan's annex leaves the P501 cell empty.
    assert_eq!(text("P501", "zh-tw"), None);
}

#[test]
fn absent_texts_are_none_and_unknown_languages_are_errors() {
    assert_eq!(statement("H999", "en").unwrap(), None);
    // EU statements have no UN translation, and UN category 3 is not in CLP.
    assert_eq!(statement("EUH066", "ja").unwrap(), None);
    assert_eq!(statement("H227", "de").unwrap(), None);
    assert!(statement("H227", "ja").unwrap().is_some());
    // Parts are never joined into a combination the source does not print.
    assert_eq!(statement("H225+H319", "en").unwrap(), None);
    assert!(statement("H225", "zh-cn").is_err());
    assert!(signal_word(Signal::Danger, "zh-cn").is_err());
    assert!("fine".parse::<Signal>().is_err());
}

#[test]
fn every_language_has_the_common_codes_signal_words_and_headings() {
    for lang in STATEMENT_LANGUAGES {
        for code in ["H225", "H318", "H411", "P210", "P280"] {
            assert!(statement(code, lang).unwrap().is_some(), "{code} {lang}");
        }
        let words = signal_word(Signal::Danger, lang).unwrap();
        assert_eq!(words.is_some(), lang != "ga", "{lang}");
        for section in 1..=16 {
            let title = sds_heading(&section.to_string(), lang).unwrap();
            assert_eq!(title.is_some(), lang != "ga", "{section} {lang}");
        }
    }
    assert_eq!(
        sds_heading("2", "en").unwrap(),
        Some("Hazards identification")
    );
    assert_eq!(
        sds_heading("2.2", "de").unwrap(),
        Some("Kennzeichnungselemente")
    );
    assert_eq!(
        signal_word(Signal::Warning, "fr").unwrap(),
        Some("Attention")
    );
}

#[test]
fn published_section_titles_tell_the_language_of_a_data_sheet() {
    use chemilva_ghs::detect_sds_language;
    for lang in ["de", "en", "es", "fr", "it", "ko", "nl", "pl", "zh-tw"] {
        let text: String = (1..=5)
            .map(|n| {
                format!(
                    "{n}. {}\n",
                    sds_heading(&n.to_string(), lang).unwrap().unwrap()
                )
            })
            .collect();
        assert_eq!(detect_sds_language(&text), Some(lang));
    }
    assert_eq!(
        detect_sds_language("Safety data sheet, hazards identification"),
        None
    );
    assert_eq!(detect_sds_language("安全データシート"), None);
}

#[test]
fn text_comparison_ignores_only_layout() {
    use chemilva_ghs::{has_blank, same_statement_text};
    assert!(same_statement_text(
        "Causes skin irritation.",
        "causes  skin irritation"
    ));
    assert!(!same_statement_text(
        "May cause cancer",
        "Suspected of causing cancer"
    ));
    assert!(has_blank("Use… to extinguish.") && !has_blank("Store locked up."));
    for text in [
        "発がんのおそれ（他の経路からのばく露が有害でないことが決定的に証明されている場合、有害なばく露経路を記載する）",
        "【換気が不十分な場合】呼吸用保護具を着用すること。",
        "[In case of inadequate ventilation] wear respiratory protection.",
        "可能致癌（如果最終證明沒有其他暴露途徑會產生此危害，則說明會產生此危害的暴露途徑）",
        "May cause cancer <state route of exposure>.",
    ] {
        assert!(has_blank(text), "{text}");
    }
    for text in [
        "pH < 2 の場合は使用しない。",
        "皮膚（または髪）に付着した場合",
    ] {
        assert!(!has_blank(text), "{text}");
    }
}

#[test]
fn japanese_titles_and_both_published_spellings_tell_japanese() {
    use chemilva_ghs::{DetectedBy, check_sds_headings, detect_language};
    let jis = "1. 化学品及び会社情報\n2. 危険有害性の要約\n3. 組成及び成分情報\n8. ばく露防止及び保護措置";
    let un = "1 物質または混合物および会社情報\n7 取扱いおよび保管上の注意\n8 ばく露防止および保護措置\n10 安定性および反応性";
    for text in [jis, un] {
        let found = detect_language(text).unwrap();
        assert_eq!(
            (found.language, found.evidence),
            ("ja", DetectedBy::Headings)
        );
    }
    let check = check_sds_headings(jis, "ja").unwrap();
    assert_eq!(check.found, [1, 2, 3, 8]);
    assert_eq!(check.missing.len(), 12);
    assert!(check_sds_headings(jis, "ga").is_err());
}

#[test]
fn spaced_out_titles_and_two_languages() {
    use chemilva_ghs::detect_language;
    let titles = |lang: &str, count: u8| -> String {
        (1..=count)
            .map(|n| format!("{}\n", sds_heading(&n.to_string(), lang).unwrap().unwrap()))
            .collect()
    };
    let spaced: String = titles("ja", 5).chars().flat_map(|c| [c, ' ']).collect();
    assert_eq!(detect_language(&spaced).unwrap().language, "ja");
    let both = format!("{}{}", titles("de", 8), titles("en", 5));
    let found = detect_language(&both).unwrap();
    assert_eq!((found.language, found.also), ("de", vec!["en"]));
}

#[test]
fn script_answers_only_where_titles_do_not() {
    use chemilva_ghs::{DetectedBy, detect_language};
    let chinese = "安全技术说明书：本产品为易燃液体，可能导致皮肤刺激。请远离火源并保持容器密闭。";
    let found = detect_language(chinese).unwrap();
    assert_eq!(
        (found.language, found.evidence),
        ("zh-cn", DetectedBy::Script)
    );
    assert_eq!(detect_language("Sicherheitsdatenblatt für Ethanol"), None);
}

#[test]
fn chinese_without_telling_characters_is_not_assigned_a_script() {
    use chemilva_ghs::script_language;
    let shared =
        "安全性化学品名成分分量危害性急救措施消防措施操作安全注意事項毒性".replace('学', "子");
    assert_eq!(script_language(&shared), Some("zh"));
}
