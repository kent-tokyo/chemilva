//! MolGraph → IUPAC systematic name generator (straight-chain acyclic scope).
//!
//! Covers the same functional groups as [`parse_iupac`]: alkanes, alkenes, alkynes,
//! alcohols, ketones, aldehydes, carboxylic acids, amines, thiols, nitriles, amides.
//!
//! # Limitations
//! - Branched chains are not supported (returns [`ResolveError::ParseError`]).
//! - Cyclic molecules are not supported.
//! - Heteroatoms must end a branch: ethers, esters, secondary amines, sulfides,
//!   sulfones, imines and thials are not supported.
//! - Ions and radicals are not supported.
//! - No stereochemistry.

use super::{alkane, BondOrder, Element, MolGraph};
use crate::error::ResolveError;

/// Convert a [`MolGraph`] into a systematic IUPAC name.
///
/// Only straight-chain acyclic molecules are supported.
/// Branched or cyclic structures return [`ResolveError::ParseError`].
pub fn mol_to_iupac(graph: &MolGraph) -> Result<String, ResolveError> {
    if graph.atoms.is_empty() {
        return Err(ResolveError::ParseError {
            pos: 0,
            msg: "empty molecule".to_string(),
        });
    }

    // Collect all carbon indices
    let carbons: Vec<usize> = (0..graph.atoms.len())
        .filter(|&i| graph.atoms[i].element == Element::C)
        .collect();

    if carbons.is_empty() {
        return Err(ResolveError::ParseError {
            pos: 0,
            msg: "no carbon atoms".to_string(),
        });
    }

    // Verify it's not cyclic: if bond_count >= atom_count it's cyclic
    let bond_count: usize = graph.bonds.iter().map(|b| b.len()).sum::<usize>() / 2;
    if bond_count >= graph.atoms.len() {
        return Err(ResolveError::ParseError {
            pos: 0,
            msg: "cyclic molecules not supported by iupac_namer".to_string(),
        });
    }

    // An ion or radical would get the name of the neutral compound.
    if !(0..graph.atoms.len()).all(|i| graph.is_normal(i)) {
        return Err(unsupported(
            "charges and radicals not supported by iupac_namer",
        ));
    }

    check_heteroatoms(graph)?;

    // Find the longest linear carbon chain (handling simple substituents attached to chain C)
    // First, collect the carbon backbone: C atoms connected only to other C atoms or heteroatoms
    // (not to other C branches — i.e., no C with 3+ C neighbours).
    for &ci in &carbons {
        let c_neighbors: usize = graph.bonds[ci]
            .iter()
            .filter(|b| graph.atoms[b.to].element == Element::C)
            .count();
        if c_neighbors > 2 {
            return Err(ResolveError::ParseError {
                pos: 0,
                msg: "branched chains not supported by iupac_namer".to_string(),
            });
        }
    }

    // Find terminal carbons (≤1 carbon neighbour)
    let terminals: Vec<usize> = carbons
        .iter()
        .copied()
        .filter(|&ci| {
            graph.bonds[ci]
                .iter()
                .filter(|b| graph.atoms[b.to].element == Element::C)
                .count()
                <= 1
        })
        .collect();

    // Trace chain from one terminal
    let start = terminals[0];
    let chain = trace_chain(graph, start);
    let chain_len = chain.len();

    if chain_len == 0 {
        return Err(ResolveError::ParseError {
            pos: 0,
            msg: "could not trace carbon chain".to_string(),
        });
    }

    // Identify the principal characteristic group (PCG) and its IUPAC priority rank.
    // We try numbering from both ends and pick the one giving the lowest locant for the PCG.
    let chain_rev: Vec<usize> = chain.iter().rev().copied().collect();

    let fwd = analyze_chain(graph, &chain)?;
    let rev = analyze_chain(graph, &chain_rev)?;

    // Choose direction: lower locant set for PCG first, then for substituents
    let chosen = choose_direction(fwd, rev);

    assemble_name(&chosen, chain_len)
}

/// Reject a heteroatom the chain analysis would silently drop or misread: one
/// joining two atoms, or bonded with an order no suffix or prefix stands for.
fn check_heteroatoms(graph: &MolGraph) -> Result<(), ResolveError> {
    for (atom, bonds) in graph.atoms.iter().zip(&graph.bonds) {
        if matches!(atom.element, Element::C | Element::H) {
            continue;
        }
        let heavy: Vec<_> = bonds
            .iter()
            .filter(|b| graph.atoms[b.to].element != Element::H)
            .collect();
        let supported = match heavy.as_slice() {
            [bond] => matches!(
                (&atom.element, &bond.order),
                (_, BondOrder::Single)
                    | (Element::O, BondOrder::Double)
                    | (Element::N, BondOrder::Triple)
            ),
            [] => true,
            _ => false,
        };
        let joins_heteroatoms = heavy
            .iter()
            .any(|b| graph.atoms[b.to].element != Element::C);
        // No suffix or prefix stands for phosphorus.
        if !supported || joins_heteroatoms || atom.element == Element::P {
            return Err(ResolveError::ParseError {
                pos: 0,
                msg: "functional group not supported by iupac_namer".to_string(),
            });
        }
    }
    Ok(())
}

// ── Chain tracing ─────────────────────────────────────────────────────────────

/// DFS from `start` following only C→C bonds, returns ordered chain.
fn trace_chain(graph: &MolGraph, start: usize) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut prev = usize::MAX;
    let mut cur = start;
    loop {
        chain.push(cur);
        let next = graph.bonds[cur]
            .iter()
            .find(|b| graph.atoms[b.to].element == Element::C && b.to != prev)
            .map(|b| b.to);
        match next {
            Some(n) => {
                prev = cur;
                cur = n;
            }
            None => break,
        }
    }
    chain
}

// ── Chain analysis ────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct ChainInfo {
    /// Locant(s) of PCG (1-based)
    pcg_locants: Vec<usize>,
    /// Suffix string for the PCG (e.g. "-ol", "-one")
    suffix: String,
    /// Prefix substituents sorted alphabetically
    prefixes: Vec<PrefixEntry>,
    /// Bond order changes (for ene/yne): (locant, 'e'=double, 'y'=triple)
    unsat: Vec<(usize, char)>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PcgKind {
    CarboxylicAcid = 8,
    Amide = 7,
    Nitrile = 6,
    Aldehyde = 5,
    Ketone = 4,
    Alcohol = 3,
    Amine = 2,
    Thiol = 1,
}

#[derive(Debug, Clone)]
struct PrefixEntry {
    /// Alphabetic name used for sorting ("chloro", "methyl", etc.)
    name: String,
    /// 1-based locants
    locants: Vec<usize>,
}

fn analyze_chain(graph: &MolGraph, chain: &[usize]) -> Result<ChainInfo, ResolveError> {
    let n = chain.len();
    let mut pcg: Option<PcgKind> = None;
    let mut pcg_locants: Vec<usize> = Vec::new();
    let mut kinds = std::collections::BTreeSet::new();
    let mut unsat: Vec<(usize, char)> = Vec::new(); // (locant, 'e' or 'y')
    let mut prefix_map: std::collections::BTreeMap<String, Vec<usize>> =
        std::collections::BTreeMap::new();

    // Examine each chain carbon
    for (pos0, &ci) in chain.iter().enumerate() {
        let locant = pos0 + 1; // 1-based

        // Check bond to next chain carbon for unsaturation
        if pos0 + 1 < n {
            let next_ci = chain[pos0 + 1];
            let bond_order = graph.bonds[ci]
                .iter()
                .find(|b| b.to == next_ci)
                .map(|b| &b.order);
            match bond_order {
                Some(BondOrder::Double) => unsat.push((locant, 'e')),
                Some(BondOrder::Triple) => unsat.push((locant, 'y')),
                _ => {}
            }
        }

        // Examine heteroatom neighbours
        for bond in &graph.bonds[ci] {
            if graph.atoms[bond.to].element == Element::C {
                continue; // skip carbon neighbours (chain or branches handled elsewhere)
            }
            let neighbour = &graph.atoms[bond.to];
            match (&neighbour.element, &bond.order) {
                (Element::O, BondOrder::Double) => {
                    // =O: could be ketone (if middle) or aldehyde (if terminal with no other O)
                    // or part of carboxylic acid (check for -OH on same carbon)
                    let has_oh = has_oxygen(graph, ci, Some(bond.to), BondOrder::Single);
                    if has_neighbour(graph, ci, |e| halogen_prefix(e).is_some()) {
                        return Err(unsupported("acyl halides are not supported by iupac_namer"));
                    }
                    if has_neighbour(graph, ci, |e| *e == Element::N) {
                        // The amide arm names this carbon.
                    } else if has_oh {
                        update_pcg(
                            &mut pcg,
                            &mut pcg_locants,
                            &mut kinds,
                            PcgKind::CarboxylicAcid,
                            locant,
                        );
                    } else if locant == 1 || locant == n {
                        update_pcg(
                            &mut pcg,
                            &mut pcg_locants,
                            &mut kinds,
                            PcgKind::Aldehyde,
                            locant,
                        );
                    } else {
                        update_pcg(
                            &mut pcg,
                            &mut pcg_locants,
                            &mut kinds,
                            PcgKind::Ketone,
                            locant,
                        );
                    }
                }
                (Element::O, BondOrder::Single) => {
                    // -OH (single bond O) — but only if not also =O on same C
                    let has_oxo = has_oxygen(graph, ci, Some(bond.to), BondOrder::Double);
                    if !has_oxo {
                        update_pcg(
                            &mut pcg,
                            &mut pcg_locants,
                            &mut kinds,
                            PcgKind::Alcohol,
                            locant,
                        );
                    }
                    // else: this -OH belongs to carboxylic acid, already handled above
                }
                (Element::N, BondOrder::Single) => {
                    // Check if there is also =O on same carbon (amide)
                    let has_oxo = has_oxygen(graph, ci, None, BondOrder::Double);
                    if has_oxo {
                        update_pcg(
                            &mut pcg,
                            &mut pcg_locants,
                            &mut kinds,
                            PcgKind::Amide,
                            locant,
                        );
                    } else {
                        update_pcg(
                            &mut pcg,
                            &mut pcg_locants,
                            &mut kinds,
                            PcgKind::Amine,
                            locant,
                        );
                    }
                }
                (Element::N, BondOrder::Triple) => {
                    update_pcg(
                        &mut pcg,
                        &mut pcg_locants,
                        &mut kinds,
                        PcgKind::Nitrile,
                        locant,
                    );
                }
                (Element::S, BondOrder::Single) => {
                    update_pcg(
                        &mut pcg,
                        &mut pcg_locants,
                        &mut kinds,
                        PcgKind::Thiol,
                        locant,
                    );
                }
                // Halogens and other substituents → prefix
                (element, _) if halogen_prefix(element).is_some() => {
                    let name = halogen_prefix(element).unwrap_or_default();
                    prefix_map.entry(name.to_string()).or_default().push(locant);
                }
                _ => {
                    // Other heteroatom patterns: ignore for now
                }
            }
        }

        // Check for carbon substituents (methyl, ethyl, etc.) — neighbours that are C
        // but NOT part of the main chain.
        let chain_set: std::collections::HashSet<usize> = chain.iter().copied().collect();
        for bond in &graph.bonds[ci] {
            if graph.atoms[bond.to].element != Element::C {
                continue;
            }
            if chain_set.contains(&bond.to) {
                continue;
            }
            // It's a carbon substituent. Measure its length.
            let sub_len = measure_branch(graph, bond.to, ci);
            let sub_name = alkyl_prefix(sub_len);
            prefix_map.entry(sub_name).or_default().push(locant);
        }
    }

    // Only one kind of group is written as a suffix, and there are no prefixes
    // for the others, so naming the molecule would drop them.
    if kinds.len() > 1 {
        return Err(unsupported(
            "more than one kind of functional group is not supported by iupac_namer",
        ));
    }

    // Build suffix string
    let suffix = build_suffix(&pcg, &pcg_locants, n, &unsat);

    // Build prefix list
    let mut prefixes: Vec<PrefixEntry> = prefix_map
        .into_iter()
        .map(|(name, mut locs)| {
            locs.sort_unstable();
            PrefixEntry {
                name,
                locants: locs,
            }
        })
        .collect();
    prefixes.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(ChainInfo {
        pcg_locants,
        suffix,
        prefixes,
        unsat,
    })
}

/// Whether an oxygen other than `except` is bonded to `atom` with `order`.
fn has_oxygen(graph: &MolGraph, atom: usize, except: Option<usize>, order: BondOrder) -> bool {
    graph.bonds[atom].iter().any(|b| {
        Some(b.to) != except && graph.atoms[b.to].element == Element::O && b.order == order
    })
}

fn has_neighbour(graph: &MolGraph, atom: usize, is: impl Fn(&Element) -> bool) -> bool {
    graph.bonds[atom]
        .iter()
        .any(|b| is(&graph.atoms[b.to].element))
}

fn unsupported(msg: &str) -> ResolveError {
    ResolveError::ParseError {
        pos: 0,
        msg: msg.to_string(),
    }
}

fn halogen_prefix(element: &Element) -> Option<&'static str> {
    match element {
        Element::F => Some("fluoro"),
        Element::Cl => Some("chloro"),
        Element::Br => Some("bromo"),
        Element::I => Some("iodo"),
        _ => None,
    }
}

fn update_pcg(
    pcg: &mut Option<PcgKind>,
    locants: &mut Vec<usize>,
    kinds: &mut std::collections::BTreeSet<PcgKind>,
    kind: PcgKind,
    loc: usize,
) {
    kinds.insert(kind.clone());
    match pcg {
        None => {
            *pcg = Some(kind);
            locants.push(loc);
        }
        Some(existing) => {
            if kind > *existing {
                *pcg = Some(kind);
                locants.clear();
                locants.push(loc);
            } else if kind == *existing {
                locants.push(loc);
            }
        }
    }
}

/// Measure straight-chain length of a substituent branch.
fn measure_branch(graph: &MolGraph, start: usize, parent: usize) -> usize {
    let mut len = 1;
    let mut prev = parent;
    let mut cur = start;
    loop {
        let next = graph.bonds[cur]
            .iter()
            .find(|b| graph.atoms[b.to].element == Element::C && b.to != prev)
            .map(|b| b.to);
        match next {
            Some(n) => {
                prev = cur;
                cur = n;
                len += 1;
            }
            None => break,
        }
    }
    len
}

fn alkyl_prefix(len: usize) -> String {
    match len {
        1 => "methyl",
        2 => "ethyl",
        3 => "propyl",
        4 => "butyl",
        5 => "pentyl",
        6 => "hexyl",
        _ => "alkyl",
    }
    .to_string()
}

// ── Suffix builder ────────────────────────────────────────────────────────────
//
// IUPAC suffix pattern after the stem:
//   - Pure alkane (no PCG, no unsat):  "ane"
//   - Pure alkene/yne (no PCG):        "-{loc}-ene" / "-{loc}-yne"
//   - PCG, no unsat:                   "an-{loc}-{term}"  e.g. "an-1-ol"
//   - PCG + unsat:                     "-{uloc}-en-{ploc}-{term}"  e.g. "-2-en-1-ol"
//
// "an" connector only appears when there is a PCG and no unsaturation.
// Unsaturation infix uses "en"/"yn" (without trailing 'e') when followed by PCG.

fn build_suffix(
    pcg: &Option<PcgKind>,
    pcg_locants: &[usize],
    n: usize,
    unsat: &[(usize, char)],
) -> String {
    match pcg {
        None => {
            if unsat.is_empty() {
                "ane".to_string()
            } else {
                // Pure ene/yne: "-2-ene" or "-2-yne"
                unsat_suffix(unsat, "ene", "yne")
            }
        }
        Some(kind) => {
            // PCG present: "an" + optional_unsat_infix + pcg_part
            let unsat_part = if unsat.is_empty() {
                "an".to_string()
            } else {
                unsat_suffix(unsat, "en", "yn")
            };
            let pcg_part = pcg_suffix_part(kind, pcg_locants, n);
            format!("{}{}", unsat_part, pcg_part)
        }
    }
}

/// Double- and triple-bond parts, e.g. "-2-ene" or "-1,3-diene". `ene`/`yne`
/// are elided to "en"/"yn" when a characteristic group follows.
fn unsat_suffix(unsat: &[(usize, char)], ene: &str, yne: &str) -> String {
    let mut out = String::new();
    for (tag, ending) in [('e', ene), ('y', yne)] {
        let locs: Vec<usize> = unsat
            .iter()
            .filter(|&&(_, t)| t == tag)
            .map(|&(l, _)| l)
            .collect();
        if !locs.is_empty() {
            let mul = multiplier_prefix(locs.len());
            out.push_str(&format!("-{}-{mul}{ending}", locs_str(&locs)));
        }
    }
    out
}

/// The PCG part of the suffix after the "an"/unsat connector.
/// e.g. Alcohol locant [1] → "-1-ol", CarboxylicAcid locant [1] n=2 → "oic acid"
fn pcg_suffix_part(kind: &PcgKind, pcg_locants: &[usize], n: usize) -> String {
    match kind {
        PcgKind::CarboxylicAcid => {
            let locs = locant_str_hide_terminal(pcg_locants, n);
            if pcg_locants.len() > 1 {
                format!("{}edioic acid", locs)
            } else {
                format!("{}oic acid", locs)
            }
        }
        PcgKind::Amide => "amide".to_string(),
        PcgKind::Nitrile => "enitrile".to_string(),
        PcgKind::Aldehyde => "al".to_string(),
        PcgKind::Ketone => {
            let locs = locant_str_show(pcg_locants);
            if pcg_locants.len() > 1 {
                format!("{}edione", locs)
            } else {
                format!("{}one", locs)
            }
        }
        PcgKind::Alcohol => {
            let locs = locant_str_show(pcg_locants);
            if pcg_locants.len() > 1 {
                format!("{}ediol", locs)
            } else {
                format!("{}ol", locs)
            }
        }
        PcgKind::Amine => {
            // Amine starts with vowel → elide 'e', no 'e' connector needed.
            let locs = locant_str_show(pcg_locants);
            format!("{}amine", locs) // "amine" or "-1-amine"
        }
        PcgKind::Thiol => {
            // Thiol starts with consonant → keep 'e' connector.
            let locs = locant_str_show(pcg_locants);
            format!("e{}thiol", locs) // "ethiol" or "e-1-thiol"
        }
    }
}

fn locs_str(locs: &[usize]) -> String {
    locs.iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Always show locant (for ketone, alcohol – position matters)
fn locant_str_show(locants: &[usize]) -> String {
    if locants.is_empty() {
        return String::new();
    }
    format!("-{}-", locs_str(locants))
}

/// Hide locant if at terminal C-1 or C-n (for acid, aldehyde)
fn locant_str_hide_terminal(locants: &[usize], n: usize) -> String {
    if locants.is_empty() {
        return String::new();
    }
    if locants.len() == 1 && (locants[0] == 1 || locants[0] == n) {
        return String::new();
    }
    format!("-{}-", locs_str(locants))
}

fn multiplier_prefix(n: usize) -> &'static str {
    match n {
        1 => "",
        2 => "di",
        3 => "tri",
        4 => "tetra",
        _ => "poly",
    }
}

// ── Direction chooser ─────────────────────────────────────────────────────────

fn choose_direction(fwd: ChainInfo, rev: ChainInfo) -> ChainInfo {
    // Compare locant sets: lower = better (IUPAC rule)
    let fwd_pcg = &fwd.pcg_locants;
    let rev_pcg = &rev.pcg_locants;

    // Compare PCG locants first
    let pcg_cmp = compare_locant_sets(fwd_pcg, rev_pcg);
    if pcg_cmp != std::cmp::Ordering::Equal {
        return if pcg_cmp == std::cmp::Ordering::Less {
            fwd
        } else {
            rev
        };
    }

    // Compare unsaturation locants
    let fwd_unsat: Vec<usize> = fwd.unsat.iter().map(|&(l, _)| l).collect();
    let rev_unsat: Vec<usize> = rev.unsat.iter().map(|&(l, _)| l).collect();
    let unsat_cmp = compare_locant_sets(&fwd_unsat, &rev_unsat);
    if unsat_cmp != std::cmp::Ordering::Equal {
        return if unsat_cmp == std::cmp::Ordering::Less {
            fwd
        } else {
            rev
        };
    }

    // Compare substituent locants alphabetically by prefix name then locants
    let fwd_sub_locs: Vec<usize> = fwd
        .prefixes
        .iter()
        .flat_map(|p| p.locants.iter().copied())
        .collect();
    let rev_sub_locs: Vec<usize> = rev
        .prefixes
        .iter()
        .flat_map(|p| p.locants.iter().copied())
        .collect();
    let sub_cmp = compare_locant_sets(&fwd_sub_locs, &rev_sub_locs);
    if sub_cmp == std::cmp::Ordering::Less {
        fwd
    } else {
        rev
    }
}

fn compare_locant_sets(a: &[usize], b: &[usize]) -> std::cmp::Ordering {
    for (x, y) in a.iter().zip(b.iter()) {
        let c = x.cmp(y);
        if c != std::cmp::Ordering::Equal {
            return c;
        }
    }
    a.len().cmp(&b.len())
}

// ── Name assembler ────────────────────────────────────────────────────────────

fn assemble_name(info: &ChainInfo, chain_len: usize) -> Result<String, ResolveError> {
    let stem = chain_stem(chain_len)?;
    let mut name = String::new();

    // Prefix part (alphabetical substituents)
    for entry in &info.prefixes {
        let mult = multiplier_prefix(entry.locants.len());
        let lstr: String = entry
            .locants
            .iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join(",");
        name.push_str(&format!("{}-{}{}-", lstr, mult, entry.name));
    }

    name.push_str(stem);
    name.push_str(&info.suffix);
    Ok(name)
}

/// Reverse lookup: chain length → IUPAC stem.
fn chain_stem(n: usize) -> Result<&'static str, ResolveError> {
    alkane::stem_for(n).ok_or_else(|| ResolveError::ParseError {
        pos: 0,
        msg: format!("chain length {n} out of supported range (1-20)"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::smiles_parser::parse_smiles;

    fn iupac(smiles: &str) -> String {
        let g = parse_smiles(smiles).unwrap_or_else(|e| panic!("parse_smiles({smiles:?}): {e}"));
        mol_to_iupac(&g).unwrap_or_else(|e| panic!("mol_to_iupac({smiles:?}): {e}"))
    }

    #[test]
    fn simple_alkanes() {
        assert_eq!(iupac("C"), "methane");
        assert_eq!(iupac("CC"), "ethane");
        assert_eq!(iupac("CCC"), "propane");
        assert_eq!(iupac("CCCC"), "butane");
        assert_eq!(iupac("CCCCC"), "pentane");
    }

    #[test]
    fn alcohols() {
        assert_eq!(iupac("CCO"), "ethan-1-ol");
        assert_eq!(iupac("CCCO"), "propan-1-ol");
        assert_eq!(iupac("CCCCO"), "butan-1-ol");
    }

    #[test]
    fn ketone() {
        assert_eq!(iupac("CC(=O)C"), "propan-2-one");
    }

    #[test]
    fn aldehyde() {
        assert_eq!(iupac("CC=O"), "ethanal");
    }

    #[test]
    fn carboxylic_acid() {
        assert_eq!(iupac("CC(=O)O"), "ethanoic acid");
    }

    #[test]
    fn alkene() {
        assert_eq!(iupac("CC=CC"), "but-2-ene");
    }

    #[test]
    fn alkyne() {
        assert_eq!(iupac("CC#CC"), "but-2-yne");
    }

    #[test]
    fn nitrile() {
        assert_eq!(iupac("CC#N"), "ethanenitrile");
    }
}
