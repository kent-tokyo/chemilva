//! IUPAC systematic name parser and molecular graph representation.
//!
//! # MVP scope
//! - Straight-chain and monocyclic C1-C20 hydrocarbons
//! - Functional group suffixes: `-ane`, `-ene`, `-yne`, `-ol`, `-one`, `-al`,
//!   `-oic acid`, `-amide`, `-amine`, `-thiol`, `-nitrile`
//! - Prefix substituents: halogens, short alkyl groups, `hydroxy`, `amino`,
//!   `mercapto`, `cyano`, `acetyl`, `formyl`
//! - Multiplier prefixes: `di-`, `tri-`, `tetra-`
//!
//! # Key types
//! - [`MolGraph`] — molecular graph (atoms + bond adjacency lists)
//! - [`parse_iupac`] — IUPAC name → MolGraph
//! - [`smiles::to_smiles`] — MolGraph → canonical SMILES
//! - [`formula::molecular_formula`] — MolGraph → Hill notation formula

pub mod formula;
mod graph;
pub mod iupac_namer;
pub mod scanner;
pub mod smiles;
pub mod smiles_parser;

mod alkane;
mod build;
mod locant;
mod substituent;
mod suffix;

use crate::error::ResolveError;
use build::build_graph;
use substituent::parse_substituents;
use suffix::SuffixGroup;

pub use graph::{Atom, Bond, BondOrder, Element, MolGraph};

// ── Entry point ───────────────────────────────────────────────────────────────

/// Parse an IUPAC systematic name (already normalized, lowercase) into a MolGraph.
/// MVP scope: straight-chain and monocyclic C1-C20, basic suffixes, simple substituents.
pub fn parse_iupac(name: &str) -> Result<MolGraph, ResolveError> {
    // Strip the "n-" prefix (e.g. "n-butane" = "butane").
    let name = name.trim().strip_prefix("n-").unwrap_or(name.trim());

    // Detect cyclo- prefix (e.g. "cyclohexane" → ring of 6 carbons).
    let (is_cyclic, name) = if let Some(rest) = name.strip_prefix("cyclo") {
        (true, rest)
    } else {
        (false, name)
    };

    // 1. Parse substituent prefix list ("2-chloro-", "3-methyl-", …)
    let (substituents, rest) = parse_substituents(name);

    // 2. Extract prefix locants that belong to the suffix (e.g. "2,4-" in "2,4-pentanedione").
    //    Distinguished from substituent locants because no substituent name follows them.
    let (prefix_suffix_locants, rest) = extract_prefix_suffix_locants(rest);

    // 3. Parse chain stem
    let (chain_len, rest) = alkane::parse_stem(rest).ok_or_else(|| ResolveError::ParseError {
        pos: 0,
        msg: format!("unrecognized chain stem in: {name:?}"),
    })?;

    // 4. Parse one or more suffix groups (handles "an" connector and compound suffixes)
    let (suffix_groups, remaining) =
        parse_suffix_groups(rest).map_err(|_| ResolveError::ParseError {
            pos: name.len() - rest.len(),
            msg: format!("unrecognized suffix in: {name:?}"),
        })?;

    if !remaining.is_empty() {
        return Err(ResolveError::ParseError {
            pos: name.len() - remaining.len(),
            msg: format!("unexpected trailing text: {remaining:?}"),
        });
    }

    build_graph(
        chain_len,
        &suffix_groups,
        &prefix_suffix_locants,
        &substituents,
        name,
        is_cyclic,
    )
}

/// Extract prefix locants that precede the stem (e.g. "2,4-" in "2,4-pentanedione").
fn extract_prefix_suffix_locants(input: &str) -> (Vec<u8>, &str) {
    if let Some((locs, rest)) = locant::parse_locant_list(input) {
        if alkane::parse_stem(rest).is_some() {
            return (locs, rest);
        }
    }
    (vec![], input)
}

/// Parse one or more suffix groups from `input`, handling the "an" connector.
fn parse_suffix_groups(input: &str) -> Result<(Vec<SuffixGroup>, &str), ()> {
    let mut groups = Vec::new();
    // A multiplied ending takes a linking "a": buta-1,3-diene.
    let mut rest = match input.strip_prefix('a') {
        Some(r) if ["-", "di", "tri", "tetra"].iter().any(|p| r.starts_with(p)) => r,
        _ => input,
    };

    loop {
        // Try "an" connector FIRST to avoid "anedione" being parsed as "ane" + "dione".
        // "ane" as a suffix falls through to the direct parse below because stripping "an"
        // from "ane" leaves "e" which strip_elision_e removes to "", and parse_suffix("")
        // returns None, so we fall through.
        if let Some(r) = rest.strip_prefix("an") {
            let r = strip_elision_e(r);
            if let Some((sg, r2)) = suffix::parse_suffix(r) {
                groups.push(sg);
                rest = r2;
                if rest.is_empty() {
                    break;
                }
                continue;
            }
        }

        // Direct parse (for -ane, -ene, -yne without "an" connector, and infix locant forms)
        if let Some((sg, r)) = suffix::parse_suffix(rest) {
            groups.push(sg);
            rest = r;
            if rest.is_empty() {
                break;
            }
            continue;
        }

        break;
    }

    if groups.is_empty() {
        Err(())
    } else {
        Ok((groups, rest))
    }
}

/// Strip the elision 'e' (from "-ane") when the suffix starts with a consonant.
/// E.g. "edione" → "dione", but "ene" is NOT stripped (it is a suffix itself).
fn strip_elision_e(input: &str) -> &str {
    match input.strip_prefix('e') {
        Some(rest) if !input.starts_with("ene") && !input.starts_with("en-") => rest,
        _ => input,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::smiles::to_smiles;

    fn smiles(name: &str) -> String {
        to_smiles(&parse_iupac(name).unwrap_or_else(|e| panic!("{name}: {e}")))
    }

    #[test]
    fn methane() {
        assert_eq!(smiles("methane"), "C");
    }

    #[test]
    fn ethane() {
        assert_eq!(smiles("ethane"), "CC");
    }

    #[test]
    fn propane() {
        assert_eq!(smiles("propane"), "CCC");
    }

    #[test]
    fn ethanol() {
        // DFS from C0(=C1): C0→C1→O → "CCO"
        assert_eq!(smiles("ethanol"), "CCO");
    }

    #[test]
    fn propan_2_one() {
        // DFS: C0→C1 (branch O at higher idx)→C2 → "CC(=O)C"
        assert_eq!(smiles("propan-2-one"), "CC(=O)C");
    }

    #[test]
    fn but_2_yne() {
        assert_eq!(smiles("but-2-yne"), "CC#CC");
    }

    #[test]
    fn two_four_pentanedione() {
        assert_eq!(smiles("2,4-pentanedione"), "CC(=O)CC(=O)C");
    }
}
