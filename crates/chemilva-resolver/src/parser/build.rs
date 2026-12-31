//! Turns the parsed parts of a name into a [`MolGraph`].

use super::substituent::{Substituent, SubstituentKind};
use super::suffix::{Suffix, SuffixGroup};
use super::{BondOrder, Element, MolGraph};
use crate::error::ResolveError;

pub(super) fn build_graph(
    chain_len: u8,
    suffix_groups: &[SuffixGroup],
    prefix_suffix_locants: &[u8],
    substituents: &[Substituent],
    name: &str,
    is_cyclic: bool,
) -> Result<MolGraph, ResolveError> {
    // Locants are 1-based; 0 would underflow the index arithmetic below.
    if prefix_suffix_locants.contains(&0)
        || suffix_groups.iter().any(|sg| sg.locants.contains(&0))
        || substituents.iter().any(|sub| sub.locants.contains(&0))
    {
        return Err(ResolveError::ParseError {
            pos: 0,
            msg: format!("locant 0 in {name:?}: locants start at 1"),
        });
    }

    let mut g = MolGraph::default();

    // Build carbon chain (C-1 = index 0)
    let carbon_indices: Vec<usize> = (0..chain_len as usize)
        .map(|_| g.add_atom(Element::C))
        .collect();

    for i in 0..carbon_indices.len().saturating_sub(1) {
        g.add_bond(carbon_indices[i], carbon_indices[i + 1], BondOrder::Single);
    }

    // For cyclo- compounds, close the ring by bonding C-1 to C-n
    if is_cyclic {
        let n = carbon_indices.len();
        if n >= 3 {
            g.add_bond(carbon_indices[0], carbon_indices[n - 1], BondOrder::Single);
        }
    }

    // Apply suffix groups
    for (sg_idx, sg) in suffix_groups.iter().enumerate() {
        // Use prefix locants only for the first suffix group when it has none of its own
        let effective_locants: Vec<u8> =
            if sg.locants.is_empty() && sg_idx == 0 && !prefix_suffix_locants.is_empty() {
                prefix_suffix_locants.to_vec()
            } else {
                sg.locants.clone()
            };
        apply_suffix(&mut g, &carbon_indices, sg, &effective_locants, name)?;
    }

    // Apply substituents
    for sub in substituents {
        apply_substituent(&mut g, &carbon_indices, sub, name)?;
    }

    g.fill_implicit_h();
    Ok(g)
}

fn apply_suffix(
    g: &mut MolGraph,
    carbons: &[usize],
    sg: &SuffixGroup,
    effective_locants: &[u8],
    name: &str,
) -> Result<(), ResolveError> {
    let count = sg.multiplier.as_ref().map(|m| m.count()).unwrap_or(1) as usize;

    // Resolve locants to 0-based indices. Default rules when unspecified:
    let locants_0: Vec<usize> = if effective_locants.is_empty() {
        match sg.suffix {
            Suffix::Ane => vec![],
            Suffix::Ene | Suffix::Yne => (0..count).map(|i| i * 2).collect(),
            Suffix::Ol => (0..count).collect(),
            Suffix::One => {
                if carbons.len() >= 3 {
                    (0..count).map(|i| i + 1).collect()
                } else {
                    vec![0]
                }
            }
            Suffix::Al | Suffix::OicAcid => {
                if count == 1 {
                    vec![0]
                } else {
                    // dioic acid: both terminal carbons
                    vec![0, carbons.len() - 1]
                }
            }
            // These suffixes handle locants internally; default is unused.
            Suffix::Amine | Suffix::Thiol | Suffix::Nitrile | Suffix::Amide => vec![],
        }
    } else {
        effective_locants.iter().map(|&l| l as usize - 1).collect()
    };

    match sg.suffix {
        Suffix::Ane => {}
        Suffix::Ene => {
            for &ci in &locants_0 {
                validate_bond_locant(ci, carbons.len(), "ene", name)?;
                upgrade_bond(g, carbons[ci], carbons[ci + 1], BondOrder::Double);
            }
        }
        Suffix::Yne => {
            for &ci in &locants_0 {
                validate_bond_locant(ci, carbons.len(), "yne", name)?;
                upgrade_bond(g, carbons[ci], carbons[ci + 1], BondOrder::Triple);
            }
        }
        Suffix::Ol => {
            let indices: Vec<usize> = if locants_0.is_empty() {
                vec![0]
            } else {
                locants_0
            };
            for ci in indices {
                validate_atom_locant(ci, carbons.len(), "ol", name)?;
                g.attach(carbons[ci], Element::O, BondOrder::Single);
            }
        }
        Suffix::One => {
            for &ci in &locants_0 {
                validate_atom_locant(ci, carbons.len(), "one", name)?;
                g.attach(carbons[ci], Element::O, BondOrder::Double);
            }
        }
        Suffix::Al => {
            for ci in chain_ends(carbons.len(), &locants_0, count) {
                validate_atom_locant(ci, carbons.len(), "al", name)?;
                g.attach(carbons[ci], Element::O, BondOrder::Double);
            }
        }
        Suffix::OicAcid => {
            let positions: Vec<usize> = if locants_0.is_empty() {
                if count == 1 {
                    vec![0]
                } else {
                    vec![0, carbons.len() - 1]
                }
            } else {
                locants_0
            };
            for ci in positions {
                validate_atom_locant(ci, carbons.len(), "oic acid", name)?;
                g.attach(carbons[ci], Element::O, BondOrder::Double);
                g.attach(carbons[ci], Element::O, BondOrder::Single);
            }
        }
        Suffix::Amine => {
            let indices: Vec<usize> = if locants_0.is_empty() {
                vec![carbons.len() - 1]
            } else {
                locants_0
            };
            for ci in indices {
                validate_atom_locant(ci, carbons.len(), "amine", name)?;
                g.attach(carbons[ci], Element::N, BondOrder::Single);
            }
        }
        Suffix::Thiol => {
            let indices: Vec<usize> = if locants_0.is_empty() {
                vec![carbons.len() - 1]
            } else {
                locants_0
            };
            for ci in indices {
                validate_atom_locant(ci, carbons.len(), "thiol", name)?;
                g.attach(carbons[ci], Element::S, BondOrder::Single);
            }
        }
        Suffix::Nitrile => {
            // -nitrile: the end carbon gains a triple bond to N (it IS part of the chain).
            for ci in chain_ends(carbons.len(), &locants_0, count) {
                validate_atom_locant(ci, carbons.len(), "nitrile", name)?;
                g.attach(carbons[ci], Element::N, BondOrder::Triple);
            }
        }
        Suffix::Amide => {
            // -amide: the end carbon gets -NH2 (single) and =O (double).
            // N added before O so DFS places =O as branch and N as continuation → "C(=O)N".
            for ci in chain_ends(carbons.len(), &locants_0, count) {
                validate_atom_locant(ci, carbons.len(), "amide", name)?;
                g.attach(carbons[ci], Element::N, BondOrder::Single);
                g.attach(carbons[ci], Element::O, BondOrder::Double);
            }
        }
    }
    Ok(())
}

/// Where a group that ends a chain goes: the stated locants, or C-1, and for
/// two of them both ends.
fn chain_ends(len: usize, locants_0: &[usize], count: usize) -> Vec<usize> {
    if !locants_0.is_empty() {
        locants_0.to_vec()
    } else if count == 1 {
        vec![0]
    } else {
        vec![0, len - 1]
    }
}

fn apply_substituent(
    g: &mut MolGraph,
    carbons: &[usize],
    sub: &Substituent,
    name: &str,
) -> Result<(), ResolveError> {
    use SubstituentKind;
    for &loc in &sub.locants {
        let ci = loc as usize - 1;
        validate_atom_locant(ci, carbons.len(), "substituent", name)?;
        let cidx = carbons[ci];
        match &sub.kind {
            SubstituentKind::Oxo => {
                g.attach(cidx, Element::O, BondOrder::Double);
            }
            SubstituentKind::Hydroxy => {
                g.attach(cidx, Element::O, BondOrder::Single);
            }
            SubstituentKind::Chloro => {
                g.attach(cidx, Element::Cl, BondOrder::Single);
            }
            SubstituentKind::Bromo => {
                g.attach(cidx, Element::Br, BondOrder::Single);
            }
            SubstituentKind::Fluoro => {
                g.attach(cidx, Element::F, BondOrder::Single);
            }
            SubstituentKind::Iodo => {
                g.attach(cidx, Element::I, BondOrder::Single);
            }
            SubstituentKind::Methyl => attach_alkyl(g, cidx, 1),
            SubstituentKind::Ethyl => attach_alkyl(g, cidx, 2),
            SubstituentKind::Propyl => attach_alkyl(g, cidx, 3),
            SubstituentKind::Butyl => attach_alkyl(g, cidx, 4),
            SubstituentKind::Pentyl => attach_alkyl(g, cidx, 5),
            SubstituentKind::Hexyl => attach_alkyl(g, cidx, 6),
            // -CH(CH3)2 : branch carbon + two methyls
            SubstituentKind::Isopropyl => {
                let branch = g.attach(cidx, Element::C, BondOrder::Single);
                attach_methyls(g, branch, 2);
            }
            // -C(CH3)3 : quaternary carbon + three methyls
            SubstituentKind::TertButyl => {
                let branch = g.attach(cidx, Element::C, BondOrder::Single);
                attach_methyls(g, branch, 3);
            }
            // -CH(CH3)CH2CH3 : branch carbon + methyl + ethyl
            SubstituentKind::SecButyl => {
                let branch = g.attach(cidx, Element::C, BondOrder::Single);
                attach_methyls(g, branch, 1);
                attach_alkyl(g, branch, 2);
            }
            // -CH2CH(CH3)2 : methylene + isopropyl
            SubstituentKind::IsoButyl => {
                let ch2 = g.attach(cidx, Element::C, BondOrder::Single);
                let branch = g.attach(ch2, Element::C, BondOrder::Single);
                attach_methyls(g, branch, 2);
            }
            SubstituentKind::Amino => {
                g.attach(cidx, Element::N, BondOrder::Single);
            }
            SubstituentKind::Mercapto => {
                g.attach(cidx, Element::S, BondOrder::Single);
            }
            SubstituentKind::Cyano => {
                // cyano- = -C≡N branch attached to chain carbon
                let cbranch = g.attach(cidx, Element::C, BondOrder::Single);
                g.attach(cbranch, Element::N, BondOrder::Triple);
            }
            SubstituentKind::Acetyl => {
                // acetyl- = -C(=O)CH3: add methyl C first so DFS writes "C(=O)C"
                let carbonyl = g.attach(cidx, Element::C, BondOrder::Single);
                g.attach(carbonyl, Element::C, BondOrder::Single);
                g.attach(carbonyl, Element::O, BondOrder::Double);
            }
            SubstituentKind::Formyl => {
                // formyl- = -CHO: one carbon double-bonded to O
                let carbonyl = g.attach(cidx, Element::C, BondOrder::Single);
                g.attach(carbonyl, Element::O, BondOrder::Double);
            }
        }
    }
    Ok(())
}

/// Attach an unbranched alkyl chain of `len` carbons to `parent`.
fn attach_alkyl(g: &mut MolGraph, parent: usize, len: usize) {
    let mut prev = parent;
    for _ in 0..len {
        prev = g.attach(prev, Element::C, BondOrder::Single);
    }
}

fn attach_methyls(g: &mut MolGraph, parent: usize, count: usize) {
    for _ in 0..count {
        g.attach(parent, Element::C, BondOrder::Single);
    }
}

fn validate_bond_locant(ci: usize, len: usize, tag: &str, name: &str) -> Result<(), ResolveError> {
    if ci + 1 >= len {
        Err(ResolveError::ParseError {
            pos: 0,
            msg: format!("{tag} locant {ci} out of range for {len}-carbon chain in {name:?}"),
        })
    } else {
        Ok(())
    }
}

fn validate_atom_locant(ci: usize, len: usize, tag: &str, name: &str) -> Result<(), ResolveError> {
    if ci >= len {
        Err(ResolveError::ParseError {
            pos: 0,
            msg: format!("{tag} locant {ci} out of range for {len}-carbon chain in {name:?}"),
        })
    } else {
        Ok(())
    }
}

fn upgrade_bond(g: &mut MolGraph, a: usize, b: usize, new_order: BondOrder) {
    for bond in &mut g.bonds[a] {
        if bond.to == b {
            bond.order = new_order.clone();
        }
    }
    for bond in &mut g.bonds[b] {
        if bond.to == a {
            bond.order = new_order.clone();
        }
    }
}
