//! Reads a concentration as a supplier wrote it. Where a line leaves two
//! readings open, no amount is taken.

/// What unit or basis the source states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AmountUnit {
    MassPercent,
    VolumePercent,
    MolePercent,
    /// A percentage whose basis is not stated.
    Percent,
    Ppm,
    /// A bare number with no unit on the line or in a column caption.
    Unstated,
}

/// Bounds are kept as written; nothing is converted or filled in.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Bounds {
    pub min: Option<String>,
    pub max: Option<String>,
    pub min_inclusive: bool,
    pub max_inclusive: bool,
    pub unit: AmountUnit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Reading {
    None,
    One { bounds: Bounds, written: String },
    Ambiguous { written: String },
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Lower,
    Upper,
}

#[derive(Clone, Copy)]
struct Mark {
    side: Side,
    inclusive: bool,
}

struct Term {
    value: String,
    unit: Option<AmountUnit>,
    mark: Option<Mark>,
    start: usize,
    end: usize,
    alone: bool,
    /// The rest of the amount is not on this line, or the comparator follows
    /// the number: a person has to read it.
    incomplete: bool,
}

const PREFIX: &[(&str, Side, bool)] = &[
    ("<=", Side::Upper, true),
    ("=<", Side::Upper, true),
    (">=", Side::Lower, true),
    ("=>", Side::Lower, true),
    ("≤", Side::Upper, true),
    ("≦", Side::Upper, true),
    ("≥", Side::Lower, true),
    ("≧", Side::Lower, true),
    ("<", Side::Upper, false),
    (">", Side::Lower, false),
    ("lessthan", Side::Upper, false),
    ("morethan", Side::Lower, false),
    ("upto", Side::Upper, true),
    ("小于", Side::Upper, false),
    ("低于", Side::Upper, false),
    ("不超过", Side::Upper, true),
    ("大于", Side::Lower, false),
];
const SUFFIX: &[(&str, Side, bool)] = &[
    ("未満", Side::Upper, false),
    ("以下", Side::Upper, true),
    ("以上", Side::Lower, true),
    ("超過", Side::Lower, false),
    ("超える", Side::Lower, false),
    ("超", Side::Lower, false),
    ("orless", Side::Upper, true),
    ("ormore", Side::Lower, true),
    ("미만", Side::Upper, false),
    ("이하", Side::Upper, true),
    ("이상", Side::Lower, true),
    ("초과", Side::Lower, false),
];
const BASES: &[(&str, AmountUnit)] = &[
    ("wt", AmountUnit::MassPercent),
    ("w/w", AmountUnit::MassPercent),
    ("mass", AmountUnit::MassPercent),
    ("weight", AmountUnit::MassPercent),
    ("質量", AmountUnit::MassPercent),
    ("重量", AmountUnit::MassPercent),
    ("质量", AmountUnit::MassPercent),
    ("vol", AmountUnit::VolumePercent),
    ("v/v", AmountUnit::VolumePercent),
    ("容量", AmountUnit::VolumePercent),
    ("体積", AmountUnit::VolumePercent),
    ("体积", AmountUnit::VolumePercent),
    ("mol", AmountUnit::MolePercent),
];

/// The basis a caption or a unit names, if any.
pub(super) fn basis_in(text: &str) -> Option<AmountUnit> {
    let t = super::squash(text);
    BASES
        .iter()
        .find(|(word, _)| t.contains(word))
        .map(|(_, unit)| *unit)
}

fn skip_spaces(c: &[char], mut i: usize) -> usize {
    while c.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    i
}

/// Match `word` at `i`, ignoring case and inner spaces.
fn eat(c: &[char], mut i: usize, word: &str) -> Option<usize> {
    for (n, w) in word.chars().enumerate() {
        if n > 0 {
            i = skip_spaces(c, i);
        }
        if c.get(i)?.to_ascii_lowercase() != w {
            return None;
        }
        i += 1;
    }
    Some(i)
}

/// A unit at `i`: an optional basis word, then `%` or `ppm`.
fn unit_at(c: &[char], i: usize) -> Option<(AmountUnit, usize)> {
    let mut i = skip_spaces(c, i);
    let mut basis = None;
    for (word, unit) in BASES {
        if let Some(mut j) = eat(c, i, word) {
            if c.get(j) == Some(&'.') {
                j += 1;
            }
            basis = Some(*unit);
            i = skip_spaces(c, j);
            break;
        }
    }
    if let Some(j) = eat(c, i, "%") {
        // "% w/w", "%(v/v)"
        let mut k = skip_spaces(c, j);
        if c.get(k) == Some(&'(') {
            k += 1;
        }
        for (word, unit) in BASES {
            if let Some(mut end) = eat(c, k, word) {
                if c.get(end) == Some(&')') {
                    end += 1;
                }
                return Some((*unit, end));
            }
        }
        return Some((basis.unwrap_or(AmountUnit::Percent), j));
    }
    eat(c, i, "ppm").map(|j| (AmountUnit::Ppm, j))
}

fn terms(c: &[char]) -> Vec<Term> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let first = i;
        while c.get(i).is_some_and(char::is_ascii_digit) {
            i += 1;
        }
        if c.get(i) == Some(&'.') && c.get(i + 1).is_some_and(char::is_ascii_digit) {
            i += 1;
            while c.get(i).is_some_and(char::is_ascii_digit) {
                i += 1;
            }
        }
        // A decimal comma: "2,5" or "0,001". "1,000" and "2,4,4-" are not.
        let mut comma = false;
        if number_end_is_plain(c, first, i) {
            let mut j = i + 1;
            while c.get(j).is_some_and(char::is_ascii_digit) {
                j += 1;
            }
            let listed = c.get(j) == Some(&',') && c.get(j + 1).is_some_and(char::is_ascii_digit);
            if !listed && (j - i - 1 <= 2 || c[first..i] == ['0']) {
                i = j;
                comma = true;
            }
        }
        let number_end = i;
        // "01-2119…" is part of a registration number.
        if c[first] == '0' && c.get(first + 1).is_some_and(char::is_ascii_digit) {
            continue;
        }
        // Part of a word, a longer number or a chain length such as C12-14.
        let before = first.checked_sub(1).map(|p| c[p]);
        if before.is_some_and(|p| p.is_ascii_alphabetic() || p == '.' || p == ',') {
            continue;
        }
        if before == Some('-') {
            let mut p = first - 1;
            while p > 0 && c[p - 1].is_ascii_digit() {
                p -= 1;
            }
            if p > 0 && p < first - 1 && c[p - 1].is_ascii_alphabetic() {
                continue;
            }
        }
        if c.get(number_end) == Some(&',')
            && c.get(number_end + 1).is_some_and(char::is_ascii_digit)
        {
            continue;
        }
        let unit = unit_at(c, number_end);
        if unit.is_none() {
            let j = if c.get(number_end) == Some(&'-') {
                number_end + 1
            } else {
                number_end
            };
            let word = &c[j..j + c[j..].iter().take_while(|c| c.is_alphabetic()).count()];
            let bound = SUFFIX.iter().any(|(w, ..)| eat(c, j, w).is_some());
            if word.len() >= 2
                && !bound
                && !["to", "or", "から", "かつ"]
                    .iter()
                    .any(|w| w.chars().eq(word.iter().copied()))
            {
                continue;
            }
        }
        let mut end = unit.map_or(number_end, |u| u.1);
        let mut unit = unit.map(|u| u.0);
        let mut mark = None;
        let after = skip_spaces(c, end);
        if let Some((side, inclusive, j)) = SUFFIX
            .iter()
            .find_map(|(w, s, inc)| eat(c, after, w).map(|j| (*s, *inc, j)))
        {
            mark = Some(Mark { side, inclusive });
            end = j;
        }
        // A comparator before the number, allowing spaces.
        let mut start = first;
        let mut head = first;
        while head > 0 && c[head - 1].is_whitespace() {
            head -= 1;
        }
        for (word, side, inclusive) in PREFIX {
            // The word ends at `head`, so its last letter stands before it.
            let ends_here = head > 0 && word.ends_with(c[head - 1].to_ascii_lowercase());
            if !ends_here {
                continue;
            }
            let letters = word.chars().count();
            // Words such as "less than" may hold one space.
            let from = head.saturating_sub(letters + 1);
            if let Some(p) = (from..head).find(|&p| eat(c, p, word) == Some(head)) {
                mark = Some(Mark {
                    side: *side,
                    inclusive: *inclusive,
                });
                start = p;
                break;
            }
        }
        // "C ≥ 3 %" is a classification limit, not what the product holds.
        if mark.is_some() && start < first {
            let mut p = start;
            while p > 0 && c[p - 1].is_whitespace() {
                p -= 1;
            }
            if p > 0 && c[p - 1] == 'C' && (p == 1 || !c[p - 2].is_alphanumeric()) {
                i = end;
                continue;
            }
        }
        if unit.is_none() {
            // "99以上%" is not written; a unit after the suffix is.
            if let Some((u, j)) = unit_at(c, end) {
                unit = Some(u);
                end = j;
            }
        }
        let open = |p: Option<&char>, extra: &str| {
            p.is_none_or(|p| p.is_whitespace() || extra.contains(*p))
        };
        let alone = open(start.checked_sub(1).and_then(|p| c.get(p)), ":(-–—~〜")
            && open(c.get(end), ",;)-–—~〜");
        let next = skip_spaces(c, end);
        let follows = c.get(skip_spaces(c, next + 1));
        let number_follows = follows.is_some_and(|f| f.is_ascii_digit() || "<>≤≥≦≧=.".contains(*f));
        // ">= 0.25 - <" with the upper bound on the next line.
        let dangling = matches!(c.get(next), Some('-' | '–' | '—' | '−')) && {
            let from = skip_spaces(c, next + 1);
            let mut j = from;
            while c.get(j).is_some_and(|c| "<>≤≥≦≧=".contains(*c)) {
                j += 1;
            }
            j > from && matches!(c.get(skip_spaces(c, j)), None | Some('\t' | '/'))
        };
        // Japanese tables write "1≧" for "1 ≧ x" and "10>" for "10 > x". Only
        // a comparator that sticks to the number and ends its cell is read.
        let mut after_number = false;
        if mark.is_none()
            && next == end
            && start == first
            && matches!(follows, None | Some('\t'))
            && let Some(&sign) = c.get(next)
        {
            let read = match sign {
                '≧' => Some((Side::Upper, true)),
                '>' => Some((Side::Upper, false)),
                '≦' => Some((Side::Lower, true)),
                _ => None,
            };
            if let Some((side, inclusive)) = read {
                mark = Some(Mark { side, inclusive });
                end = next + 1;
                after_number = true;
            }
        }
        let next = if after_number {
            skip_spaces(c, end)
        } else {
            next
        };
        let incomplete = dangling
            || match c.get(next) {
                // "45% ~" with the upper bound on the next line.
                Some('~' | '〜' | '～') => !number_follows,
                Some('-' | '–' | '—' | '−') => {
                    (unit.is_some() || mark.is_some()) && matches!(follows, None | Some('\t' | '/'))
                }
                // "1≧", "10>": the comparator stands after the number.
                Some('<' | '>' | '≤' | '≥' | '≦' | '≧') => !number_follows,
                _ => false,
            };
        let mut value: String = c[first..number_end].iter().collect();
        if comma {
            value = value.replace(',', ".");
        }
        found.push(Term {
            value,
            incomplete,
            unit,
            mark,
            start,
            end,
            alone,
        });
        i = end.max(number_end);
    }
    found
}

/// A `,` after the digits that started at `first`, followed by a digit.
fn number_end_is_plain(c: &[char], first: usize, end: usize) -> bool {
    !c[first..end].contains(&'.')
        && c.get(end) == Some(&',')
        && c.get(end + 1).is_some_and(char::is_ascii_digit)
}

/// Whether `from..to` is all that its cell says. A bare number beside words is
/// a hazard category, a footnote or another identifier, not an amount.
fn fills_cell(c: &[char], from: usize, to: usize) -> bool {
    let edge = |p: usize| {
        c[p] == '\t'
            || (c[p] == '/' && p > 0 && p + 1 < c.len() && c[p - 1] == ' ' && c[p + 1] == ' ')
    };
    let left = (0..from).rev().find(|&p| edge(p)).map_or(0, |p| p + 1);
    let right = (to..c.len()).find(|&p| edge(p)).unwrap_or(c.len());
    c[left..from]
        .iter()
        .chain(&c[to..right])
        .all(|c| !c.is_alphanumeric() || *c == '約')
}

fn is_dash(between: &str) -> bool {
    matches!(
        between.trim(),
        "-" | "–" | "—" | "−" | "~" | "〜" | "to" | "から"
    )
}

/// A comparator that ends just before `end`: where it starts, and whether it
/// includes the bound. Only "less than" forms stand around a variable.
fn less_before(c: &[char], end: usize) -> Option<(usize, bool)> {
    let mut i = end;
    while i > 0 && c[i - 1] == ' ' {
        i -= 1;
    }
    match (
        i.checked_sub(2).map(|p| c[p]),
        i.checked_sub(1).map(|p| c[p]),
    ) {
        (Some('<'), Some('=')) => Some((i - 2, true)),
        (_, Some('≤' | '≦')) => Some((i - 1, true)),
        (_, Some('<')) => Some((i - 1, false)),
        _ => None,
    }
}

fn less_after(c: &[char], from: usize) -> Option<(usize, bool)> {
    let i = skip_spaces(c, from);
    match (c.get(i), c.get(i + 1)) {
        (Some('<'), Some('=')) => Some((i + 2, true)),
        (Some('≤' | '≦'), _) => Some((i + 1, true)),
        (Some('<'), _) => Some((i + 1, false)),
        _ => None,
    }
}

/// "2.5 <= x % < 10": a range written around a variable.
fn around_variable(c: &[char], caption: Option<AmountUnit>) -> Option<Reading> {
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let part_of_number =
        |i: usize| digit(i) || (matches!(c.get(i), Some('.' | ',')) && digit(i + 1));
    (0..c.len())
        .filter(|&x| matches!(c[x], 'x' | 'X'))
        .find_map(|x| {
            let (left, min_inclusive) = less_before(c, x)?;
            let mut end = left;
            while end > 0 && c[end - 1] == ' ' {
                end -= 1;
            }
            let mut start = end;
            while start > 0 && (c[start - 1].is_ascii_digit() || matches!(c[start - 1], '.' | ','))
            {
                start -= 1;
            }
            let after = unit_at(c, x + 1);
            let (right, max_inclusive) = less_after(c, after.map_or(x + 1, |u| u.1))?;
            let from = skip_spaces(c, right);
            let mut to = from;
            while part_of_number(to) {
                to += 1;
            }
            let value = |from: usize, to: usize| {
                let text = c[from..to].iter().collect::<String>().replace(',', ".");
                text.parse::<f64>().ok().map(|n| (text, n))
            };
            let ((min, low), (max, high)) = (value(start, end)?, value(from, to)?);
            let trailing = unit_at(c, to);
            let unit = after.or(trailing).map(|u| u.0);
            let unit = unit.or(caption).unwrap_or(AmountUnit::Unstated);
            let limit = if unit == AmountUnit::Ppm { 1e6 } else { 100.0 };
            (low <= high && high <= limit).then(|| Reading::One {
                bounds: Bounds {
                    min: Some(min),
                    max: Some(max),
                    min_inclusive,
                    max_inclusive,
                    unit,
                },
                written: c[start..trailing.map_or(to, |u| u.1)].iter().collect(),
            })
        })
}

/// `caption` is the unit a column caption gives to bare numbers.
pub(super) fn read(text: &str, caption: Option<AmountUnit>) -> Reading {
    // Every reading is built from digits, and most cells are names.
    if !text.bytes().any(|b| b.is_ascii_digit()) {
        return Reading::None;
    }
    let c: Vec<char> = text.chars().collect();
    if let Some(reading) = around_variable(&c, caption) {
        return reading;
    }
    let found = terms(&c);
    let span = |from: usize, to: usize| c[from..to].iter().collect::<String>().trim().to_string();
    let mut readings: Vec<(u8, usize, usize, Bounds)> = Vec::new();
    if let Some(t) = found.iter().find(|t| t.incomplete) {
        return Reading::Ambiguous {
            written: span(t.start, t.end),
        };
    }
    let mut i = 0;
    while i < found.len() {
        let a = &found[i];
        let b = found.get(i + 1);
        let between = b.map(|b| span(a.end, b.start)).unwrap_or_default();
        let pair = b.filter(|b| {
            is_dash(&between)
                || (matches!(between.as_str(), "" | "," | "、" | "かつ" | "and")
                    && matches!((a.mark, b.mark), (Some(x), Some(y)) if x.side != y.side))
        });
        i += if pair.is_some() { 2 } else { 1 };
        let unit = a.unit.or(pair.and_then(|b| b.unit));
        let marked = unit.is_some() || a.mark.is_some() || pair.is_some_and(|b| b.mark.is_some());
        if !marked && !(a.alone && pair.is_none_or(|b| b.alone)) {
            continue;
        }
        let end = pair.map_or(a.end, |b| b.end);
        if !marked && !fills_cell(&c, a.start, end) {
            continue;
        }
        let mut bounds = Bounds {
            min: Some(a.value.clone()),
            max: Some(a.value.clone()),
            min_inclusive: true,
            max_inclusive: true,
            unit: unit.or(caption).unwrap_or(AmountUnit::Unstated),
        };
        if let Some(b) = pair {
            let (low, high) = if a.mark.is_some_and(|m| m.side == Side::Upper) {
                (b, a)
            } else {
                (a, b)
            };
            bounds.min = Some(low.value.clone());
            bounds.max = Some(high.value.clone());
            bounds.min_inclusive = low.mark.is_none_or(|m| m.inclusive);
            bounds.max_inclusive = high.mark.is_none_or(|m| m.inclusive);
        } else if let Some(mark) = a.mark {
            match mark.side {
                Side::Upper => {
                    bounds.min = None;
                    bounds.max_inclusive = mark.inclusive;
                }
                Side::Lower => {
                    bounds.max = None;
                    bounds.min_inclusive = mark.inclusive;
                }
            }
        }
        // Over the whole or running backwards is a number of another kind.
        let limit = if bounds.unit == AmountUnit::Ppm {
            1e6
        } else {
            100.0
        };
        let num = |v: &Option<String>| v.as_deref().and_then(|v| v.parse::<f64>().ok());
        let (min, max) = (num(&bounds.min), num(&bounds.max));
        if max.is_some_and(|m| m > limit)
            || min.is_some_and(|m| m > limit)
            || min.zip(max).is_some_and(|(a, b)| a > b)
        {
            continue;
        }
        // A unit or a bound outranks a bare number, a range outranks one value.
        let rank = u8::from(marked) * 2 + u8::from(pair.is_some());
        readings.push((rank, a.start, end, bounds));
    }
    let best = readings.iter().map(|r| r.0).max();
    readings.retain(|r| Some(r.0) == best);
    match readings.len() {
        0 => Reading::None,
        1 => {
            let (_, start, end, bounds) = readings.remove(0);
            Reading::One {
                bounds,
                written: span(start, end),
            }
        }
        _ => Reading::Ambiguous {
            written: readings
                .iter()
                .map(|r| span(r.1, r.2))
                .collect::<Vec<_>>()
                .join(" / "),
        },
    }
}

#[cfg(test)]
mod postfix_tests {
    use super::*;

    fn bounds(text: &str) -> Option<(Option<String>, Option<String>, bool, bool)> {
        match read(text, Some(AmountUnit::Percent)) {
            Reading::One { bounds: b, .. } => {
                Some((b.min, b.max, b.min_inclusive, b.max_inclusive))
            }
            _ => None,
        }
    }

    #[test]
    fn a_comparator_after_the_number_bounds_the_variable() {
        let some = |s: &str| Some(s.to_string());
        assert_eq!(bounds("1≧"), Some((None, some("1"), true, true)));
        assert_eq!(bounds("10>"), Some((None, some("10"), true, false)));
        assert_eq!(bounds("5≦"), Some((some("5"), None, true, true)));
        // Cut short or part of something longer: a person reads it.
        assert_eq!(bounds("10 <"), None);
        assert_eq!(bounds("10 >"), None);
    }
}
