/// Document language for SDS extraction and output generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Language {
    /// Japanese (日本語) — default
    #[default]
    Japanese,
    /// English
    English,
    /// Simplified Chinese (简体中文)
    ChineseSimplified,
    /// Traditional Chinese (繁體中文)
    ChineseTraditional,
    /// Korean (한국어)
    Korean,
}

impl Language {
    /// BCP-47 language tag.
    pub fn bcp47(&self) -> &'static str {
        match self {
            Self::Japanese => "ja",
            Self::English => "en",
            Self::ChineseSimplified => "zh-CN",
            Self::ChineseTraditional => "zh-TW",
            Self::Korean => "ko",
        }
    }

    /// Human-readable name of the language in English.
    pub fn name_en(&self) -> &'static str {
        match self {
            Self::Japanese => "Japanese",
            Self::English => "English",
            Self::ChineseSimplified => "Simplified Chinese",
            Self::ChineseTraditional => "Traditional Chinese",
            Self::Korean => "Korean",
        }
    }
}

/// Heuristically detect the language of an SDS document from its extracted text.
///
/// Detection order:
/// 0. Fewer than 30 non-whitespace characters → [`Language::Japanese`] (default, not enough text)
/// 1. Hiragana or katakana present → [`Language::Japanese`], else Hangul → [`Language::Korean`]
/// 2. No CJK ideographs AND text is substantially Latin (≥ 30 % of meaningful chars are
///    ASCII printable a-z/A-Z/0-9) → [`Language::English`]
///    This avoids misclassifying Japanese PDFs whose pdftotext output contains only garbage
///    ASCII (e.g. garbled CID/Shift-JIS font metrics) as English.
/// 3. Fewer than 20 CJK characters → [`Language::Japanese`] (not enough CJK to distinguish)
/// 4. Traditional-Chinese-only characters outnumber simplified-only → [`Language::ChineseTraditional`]
/// 5. Otherwise → [`Language::ChineseSimplified`]
///
/// Works on as little as ~200 characters of text. No LLM or network call required.
pub fn detect_language(text: &str) -> Language {
    // Not enough text to analyse reliably (e.g. image-only or encrypted PDF returned empty).
    // Fall back to the default language (Japanese) rather than incorrectly guessing English.
    let meaningful_chars = text.chars().filter(|c| !c.is_whitespace()).count();
    if meaningful_chars < 30 {
        return Language::default();
    }

    // Kana, Hangul and Chinese characters: the rule shared with `chemilva-ghs`.
    match chemilva_ghs::script_language(text) {
        Some("ja") => return Language::Japanese,
        Some("ko") => return Language::Korean,
        Some("zh-tw") => return Language::ChineseTraditional,
        // Too close to tell: keep the majority, simplified on a tie.
        Some("zh") => {
            let (simplified, traditional) = chemilva_ghs::chinese_characters(text);
            return if traditional > simplified {
                Language::ChineseTraditional
            } else {
                Language::ChineseSimplified
            };
        }
        Some(_) => return Language::ChineseSimplified,
        None => {}
    }

    // Fewer than 20 CJK characters are left.
    // Check whether the text is substantially Latin before concluding it is English.
    //
    // Rationale: pdftotext applied to CID/Shift-JIS Japanese PDFs can produce garbled ASCII
    // (font metric codes, fallback glyphs, etc.) that contains no kana and no CJK characters.
    // We require ≥ 30 % of meaningful chars to be basic Latin letters/digits to call English.
    let latin_alphanum = text
        .chars()
        .filter(|c| c.is_ascii_alphabetic() || c.is_ascii_digit())
        .count();
    if latin_alphanum * 100 >= meaningful_chars * 30 {
        Language::English
    } else {
        // Not enough Latin signal — garbled CID font output or near-empty text.
        Language::default() // Japanese
    }
}

/// A language outside [`Language`] that the section titles show, such as `de`.
/// [`detect_language`] can only answer `English` for such a sheet, so callers
/// use this to avoid claiming that.
pub fn detect_other_language(text: &str) -> Option<&'static str> {
    chemilva_ghs::detect_sds_language(text)
        .filter(|lang| !matches!(*lang, "ja" | "en" | "ko" | "zh-tw"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japanese_kana_detected() {
        let text = "安全データシート\n製品名：テストシリカ\nSection 1 化学品及び会社情報";
        assert_eq!(detect_language(text), Language::Japanese);
    }

    #[test]
    fn korean_sds_detected() {
        let text = "물질안전보건자료\n제품명: 에탄올\n유해성 위험성: 고인화성 액체 및 증기\n";
        assert_eq!(detect_language(text), Language::Korean);
    }

    #[test]
    fn english_sds_detected() {
        let text = "Safety Data Sheet\nSection 1: Identification\nProduct name: Test Chemical\n\
                    Supplier: ABC Corp, 123 Industrial Blvd, City, Country\n\
                    Emergency telephone: +1-800-555-1234";
        assert_eq!(detect_language(text), Language::English);
    }

    #[test]
    fn simplified_chinese_detected() {
        let text = "安全技术说明书\n产品名称：测试化学品\n公司名称：某某化工有限公司\n\
                    危险性概述：本产品为易燃液体，可能导致皮肤刺激。";
        assert_eq!(detect_language(text), Language::ChineseSimplified);
    }

    #[test]
    fn traditional_chinese_detected() {
        let text = "安全資料表\n產品名稱：測試化學品\n公司名稱：某某化工有限公司\n\
                    危害辨識資料：本產品為易燃液體，可能導致皮膚刺激。";
        assert_eq!(detect_language(text), Language::ChineseTraditional);
    }

    /// Garbled CID/Shift-JIS font output from pdftotext should NOT be classified as English.
    /// Such output typically contains lots of punctuation / special chars but few a-z letters.
    #[test]
    fn garbled_cid_font_output_defaults_to_japanese() {
        // Simulate pdftotext output for a Shift-JIS PDF where only font metrics survive:
        // lots of punctuation/brackets but no meaningful Latin words or CJK characters.
        let garbled = "(.)(.)(.)(.)(.)(.)(.)[][][][][]{}{}{}^^^***///\\\\\\###@@@";
        // 30+ non-whitespace chars, no kana, no CJK, but also < 30% alphabetic
        assert_eq!(
            detect_language(garbled),
            Language::Japanese,
            "garbled CID font output should default to Japanese"
        );
    }

    #[test]
    fn german_titles_are_not_reported_as_english() {
        let text = (1..=5)
            .map(|n| {
                chemilva_ghs::sds_heading(&n.to_string(), "de")
                    .unwrap()
                    .unwrap()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(detect_other_language(&text), Some("de"));
        assert_eq!(detect_other_language("Safety Data Sheet for ethanol"), None);
    }

    #[test]
    fn empty_text_defaults_to_japanese() {
        assert_eq!(detect_language(""), Language::Japanese);
        assert_eq!(detect_language("   "), Language::Japanese);
    }
}
