//! SMILES string → [`MolGraph`] parser.
//!
//! Supports the organic-subset SMILES used by the existing SMILES generator:
//! - Atoms: `C N O S P F Cl Br I` (implicit H)
//! - Bracketed atoms of those elements and `H`, with the hydrogen count and charge
//!   they state: `[OH2]`, `[NH4+]`, `[O-]`
//! - Bonds: implicit single, `=` double, `#` triple
//! - Branches: `(...)`
//! - Ring closures: digit `1`-`9` or `%nn`
//!
//! **Not supported** (returns [`ResolveError::ParseError`]):
//! - Aromatic atoms (`c`, `n`, `o`, …)
//! - Stereo (`@`, `/`, `\`)
//! - Isotopes (`[13C]`)

use std::collections::HashMap;

use super::{Atom, Bond, BondOrder, Element, MolGraph};
use crate::error::ResolveError;

/// Parse a SMILES string into a [`MolGraph`].
///
/// # Errors
///
/// Returns [`ResolveError::ParseError`] for unsupported syntax or malformed input.
///
/// # Examples
///
/// ```rust
/// use chemilva_resolver::parser::smiles_parser::parse_smiles;
///
/// let g = parse_smiles("CCO").unwrap();
/// assert_eq!(g.atoms.len(), 3); // 2 C + 1 O
/// ```
pub fn parse_smiles(smiles: &str) -> Result<MolGraph, ResolveError> {
    let mut graph = MolGraph::default();
    // Stack of atom indices for branch tracking.
    let mut stack: Vec<usize> = Vec::new();
    // Ring-closure map: ring_number → (atom_index, bond_order)
    let mut ring_open: HashMap<u32, (usize, BondOrder)> = HashMap::new();
    // Next bond order override (from `=` or `#` before the atom)
    let mut next_bond = BondOrder::Single;
    // A bond symbol that has not been followed by its atom or ring number yet
    let mut open_bond = false;
    // Index of the previously added atom (-1 = none yet)
    let mut prev: Option<usize> = None;
    // Bracket atoms, which state their own hydrogens and charge
    let mut bracketed: Vec<(usize, Atom)> = Vec::new();

    let mut chars = smiles.char_indices().peekable();

    while let Some((pos, c)) = chars.next() {
        match c {
            // ── Bonds ──────────────────────────────────────────────────────
            '=' | '#' | '-' => {
                if open_bond || prev.is_none() {
                    return Err(err(pos, "bond with no preceding atom"));
                }
                next_bond = match c {
                    '=' => BondOrder::Double,
                    '#' => BondOrder::Triple,
                    _ => BondOrder::Single,
                };
                open_bond = true;
                continue;
            }

            // ── Branches ───────────────────────────────────────────────────
            '(' => {
                if open_bond {
                    return Err(err(pos, "bond before '('"));
                }
                stack.push(prev.ok_or_else(|| err(pos, "'(' with no preceding atom"))?);
                continue;
            }
            ')' => {
                if open_bond {
                    return Err(err(pos, "bond before ')'"));
                }
                prev = Some(stack.pop().ok_or_else(|| err(pos, "unmatched ')'"))?);
                continue;
            }

            // ── Ring closures ──────────────────────────────────────────────
            '%' | '0'..='9' => {
                let num = match c.to_digit(10) {
                    Some(digit) => digit,
                    None => parse_two_digit_ring(pos, &mut chars)?,
                };
                close_ring(
                    &mut graph,
                    &mut ring_open,
                    prev,
                    num,
                    next_bond.clone(),
                    pos,
                )?;
                next_bond = BondOrder::Single;
                open_bond = false;
                continue;
            }

            // ── Bracketed atom [X] ─────────────────────────────────────────
            '[' => {
                let atom = parse_bracket_atom(pos, &mut chars)?;
                add_atom_to_graph(&mut graph, &mut prev, &next_bond, atom.element.clone());
                bracketed.push((graph.atoms.len() - 1, atom));
                next_bond = BondOrder::Single;
                open_bond = false;
                continue;
            }

            // ── Organic-subset atoms ───────────────────────────────────────
            'C' => {
                // 'C' alone = Carbon, 'Cl' = Chlorine
                let elem = if chars.peek().map(|&(_, x)| x) == Some('l') {
                    chars.next();
                    Element::Cl
                } else {
                    Element::C
                };
                add_atom_to_graph(&mut graph, &mut prev, &next_bond, elem);
                next_bond = BondOrder::Single;
                open_bond = false;
            }
            'N' | 'O' | 'S' | 'P' | 'F' | 'I' => {
                let elem = char_to_element(c, pos)?;
                add_atom_to_graph(&mut graph, &mut prev, &next_bond, elem);
                next_bond = BondOrder::Single;
                open_bond = false;
            }
            'B' => {
                // Could be Br
                if chars.peek().map(|&(_, x)| x) == Some('r') {
                    chars.next();
                    add_atom_to_graph(&mut graph, &mut prev, &next_bond, Element::Br);
                } else {
                    return Err(err(pos, "bare 'B' atom not supported; use [B] or Br"));
                }
                next_bond = BondOrder::Single;
                open_bond = false;
            }
            'c' | 'n' | 'o' | 's' | 'p' => {
                return Err(err(pos, "aromatic atoms not supported"));
            }
            '.' => {
                // Disconnected component — not supported
                return Err(err(pos, "disconnected SMILES ('.') not supported"));
            }
            '@' | '/' | '\\' => {
                return Err(err(pos, "stereochemistry not supported"));
            }
            ' ' | '\t' | '\n' | '\r' => {
                // Skip whitespace (should not normally appear)
                continue;
            }
            other => {
                return Err(err(pos, &format!("unexpected character {other:?}")));
            }
        }
    }

    if open_bond {
        return Err(err(smiles.len(), "bond with no following atom"));
    }
    if !stack.is_empty() {
        return Err(err(smiles.len(), "unclosed '('"));
    }
    if !ring_open.is_empty() {
        return Err(ResolveError::ParseError {
            pos: smiles.len(),
            msg: "unclosed ring closure in SMILES".to_string(),
        });
    }

    graph.fill_implicit_h();
    for (idx, atom) in bracketed {
        graph.atoms[idx] = atom;
    }
    Ok(graph)
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn err(pos: usize, msg: &str) -> ResolveError {
    ResolveError::ParseError {
        pos,
        msg: msg.to_string(),
    }
}

fn char_to_element(c: char, pos: usize) -> Result<Element, ResolveError> {
    match c {
        'C' => Ok(Element::C),
        'N' => Ok(Element::N),
        'O' => Ok(Element::O),
        'S' => Ok(Element::S),
        'P' => Ok(Element::P),
        'F' => Ok(Element::F),
        'I' => Ok(Element::I),
        other => Err(err(pos, &format!("unsupported element symbol {other:?}"))),
    }
}

/// The two digits of a `%nn` ring closure.
fn parse_two_digit_ring(
    pos: usize,
    chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
) -> Result<u32, ResolveError> {
    let (_, d1) = chars
        .next()
        .ok_or_else(|| err(pos, "expected digit after %"))?;
    let (_, d2) = chars
        .next()
        .ok_or_else(|| err(pos, "expected two digits after %"))?;
    match (d1.to_digit(10), d2.to_digit(10)) {
        (Some(tens), Some(ones)) => Ok(tens * 10 + ones),
        _ => Err(err(pos, "non-digit in %nn ring closure")),
    }
}

/// Parse a bracketed atom `[...]`, consuming chars up through `]`.
///
/// The hydrogen count is the one written: `[O]` has none.
fn parse_bracket_atom(
    open_pos: usize,
    chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
) -> Result<Atom, ResolveError> {
    let mut body = String::new();
    loop {
        match chars.next() {
            None => return Err(err(open_pos, "unclosed '['")),
            Some((_, ']')) => break,
            Some((_, c)) => body.push(c),
        }
    }

    if body.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(err(open_pos, "isotopes not supported"));
    }
    if body.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err(err(open_pos, "aromatic atoms not supported"));
    }
    // The symbol: one character and the lowercase letters after it.
    let symbol_len = body
        .char_indices()
        .skip(1)
        .find(|(_, c)| !c.is_ascii_lowercase())
        .map_or(body.len(), |(i, _)| i);
    let (symbol, mut rest) = body.split_at(symbol_len);
    let element = match symbol {
        "C" => Element::C,
        "N" => Element::N,
        "O" => Element::O,
        "S" => Element::S,
        "P" => Element::P,
        "F" => Element::F,
        "Cl" => Element::Cl,
        "Br" => Element::Br,
        "I" => Element::I,
        "H" => Element::H,
        other => {
            return Err(err(
                open_pos,
                &format!("unsupported element in brackets: {other:?}"),
            ))
        }
    };
    if rest.starts_with('@') {
        return Err(err(open_pos, "stereochemistry not supported"));
    }

    let mut implicit_h = 0;
    if element != Element::H {
        if let Some(after) = rest.strip_prefix('H') {
            (implicit_h, rest) = match after.chars().next().and_then(|c| c.to_digit(10)) {
                Some(count) => (count as u8, &after[1..]),
                None => (1, after),
            };
        }
    }

    let (charge, rest) = parse_charge(rest);
    if let Some(other) = rest.chars().next() {
        return Err(err(
            open_pos,
            &format!("unexpected char {other:?} in bracket atom"),
        ));
    }
    Ok(Atom {
        element,
        charge,
        implicit_h,
    })
}

/// The charge at the start of `text` (`+`, `-2`, `++`) and what follows it.
fn parse_charge(text: &str) -> (i8, &str) {
    let (sign, after) = if let Some(after) = text.strip_prefix('+') {
        (1, after)
    } else if let Some(after) = text.strip_prefix('-') {
        (-1, after)
    } else {
        return (0, text);
    };
    if let Some(digit) = after.chars().next().and_then(|c| c.to_digit(10)) {
        return (sign * digit as i8, &after[1..]);
    }
    // The older form that repeats the sign once.
    match after.strip_prefix(&text[..1]) {
        Some(rest) => (2 * sign, rest),
        None => (sign, after),
    }
}

fn add_atom_to_graph(
    graph: &mut MolGraph,
    prev: &mut Option<usize>,
    bond: &BondOrder,
    elem: Element,
) {
    let idx = graph.add_atom(elem);
    if let Some(p) = *prev {
        graph.add_bond(p, idx, bond.clone());
    }
    *prev = Some(idx);
}

fn close_ring(
    graph: &mut MolGraph,
    ring_open: &mut HashMap<u32, (usize, BondOrder)>,
    current: Option<usize>,
    num: u32,
    bond: BondOrder,
    pos: usize,
) -> Result<(), ResolveError> {
    let cur = current.ok_or_else(|| err(pos, "ring closure with no current atom"))?;
    if let Some((open_idx, open_bond)) = ring_open.remove(&num) {
        // Use the higher-order bond if two are specified
        let order = if bond != BondOrder::Single {
            bond
        } else {
            open_bond
        };
        graph.bonds[open_idx].push(Bond {
            to: cur,
            order: order.clone(),
        });
        graph.bonds[cur].push(Bond {
            to: open_idx,
            order,
        });
    } else {
        ring_open.insert(num, (cur, bond));
    }
    Ok(())
}

// ── Cl/Br two-char lookahead is handled in main loop ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::smiles::to_smiles;

    fn roundtrip(s: &str) -> String {
        to_smiles(&parse_smiles(s).unwrap_or_else(|e| panic!("parse_smiles({s:?}): {e}")))
    }

    #[test]
    fn simple_alkanes() {
        assert_eq!(roundtrip("C"), "C");
        assert_eq!(roundtrip("CC"), "CC");
        assert_eq!(roundtrip("CCC"), "CCC");
    }

    #[test]
    fn ethanol() {
        // CCO → parse → to_smiles should give "CCO"
        let g = parse_smiles("CCO").unwrap();
        assert_eq!(g.atoms.len(), 3);
        assert_eq!(to_smiles(&g), "CCO");
    }

    #[test]
    fn double_bond() {
        let g = parse_smiles("CC=CC").unwrap();
        assert_eq!(to_smiles(&g), "CC=CC");
    }

    #[test]
    fn ring() {
        let g = parse_smiles("C1CCCCC1").unwrap();
        assert_eq!(to_smiles(&g), "C1CCCCC1");
    }

    #[test]
    fn branch() {
        // isopropanol: CC(C)O
        let g = parse_smiles("CC(C)O").unwrap();
        assert_eq!(to_smiles(&g), "CC(C)O");
    }

    #[test]
    fn chlorine() {
        let g = parse_smiles("CCCl").unwrap();
        assert_eq!(to_smiles(&g), "CCCl");
    }

    #[test]
    fn nitrile() {
        let g = parse_smiles("CC#N").unwrap();
        assert_eq!(to_smiles(&g), "CC#N");
    }

    #[test]
    fn aromatic_error() {
        assert!(parse_smiles("c1ccccc1").is_err());
    }
}
