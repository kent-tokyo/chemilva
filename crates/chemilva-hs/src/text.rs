use crate::MatchKind;

/// Folds width, case, spaces and hyphens so that the same wording compares equal.
pub(crate) fn fold(text: &str) -> String {
    text.replace("化学的に単一の", "")
        .chars()
        .map(|c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            // Katakana and hiragana spellings of one name, as in "ヨウ素".
            '\u{30a1}'..='\u{30f6}' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            _ => c,
        })
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '‐' | '―' | '−'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// The whole description and, when it is a name followed only by its synonym
/// ("塩化水素（塩酸）"), each of the two.
pub(crate) fn variants(description: &str, split_list: bool) -> Vec<String> {
    // Statistical lines are numbered "1 ...", "2 ...".
    let text = match description.split_once(' ') {
        Some((n, rest)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => description,
    };
    let folded = fold(text);
    let mut result: Vec<String> = synonyms(&folded).into_iter().flatten().collect();
    let names = if split_list {
        listed(&folded)
    } else {
        Vec::new()
    };
    result.extend(names.into_iter().flat_map(|name| {
        let parts = synonyms(name).into_iter().flatten();
        parts.chain([name.to_owned()]).collect::<Vec<_>>()
    }));
    result.push(folded);
    result
}

fn synonyms(folded: &str) -> Option<[String; 2]> {
    folded
        .strip_suffix(')')
        .and_then(|s| s.split_once('('))
        .filter(|(head, inner)| !head.is_empty() && !inner.contains(['(', ')']))
        .map(|(head, inner)| [head.to_owned(), inner.to_owned()])
}

/// The names of a line that only lists substances ("A、B及びC"). Wording that
/// covers more than the names themselves is left whole.
fn listed(folded: &str) -> Vec<&str> {
    let qualified = ["並びに", "その他", "これら", "その塩", "のもの", "もの（"];
    if !folded.contains("及び") || qualified.iter().any(|w| folded.contains(w)) {
        return Vec::new();
    }
    folded.split('、').flat_map(|p| p.split("及び")).collect()
}

/// The best way `query`, which must already be folded, matches one of the
/// [`variants`] of the descriptions. With their `split_list`, each name in a line
/// that lists several counts as the line's own.
pub(crate) fn rank(query: &str, variants: &[String]) -> Option<MatchKind> {
    if variants.iter().any(|v| v == query) {
        Some(MatchKind::Exact)
    } else if variants.iter().any(|v| v.starts_with(query)) {
        Some(MatchKind::Prefix)
    } else {
        variants
            .iter()
            .any(|v| v.contains(query))
            .then_some(MatchKind::Contains)
    }
}
