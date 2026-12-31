//! Headings of chapter 29 read from functional groups, and subheadings where the
//! table's own split settles them. Every atom other than carbon and hydrogen has
//! to belong to a recognised group, otherwise there is no answer: an
//! unrecognised group could move the product to a later heading.
use crate::inorganic;
use crate::named::{NAMED, VITAMINS};
use chematic_core::{BondOrder, Molecule};
use chematic_smarts::{MatchConfig, find_match_atom_sets_perceived, parse_smarts};
use chemilva_core::Error;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reading {
    /// A four-digit heading or a six-digit subheading; `None` when the
    /// structure is outside the rules.
    pub code: Option<String>,
    pub groups: Vec<&'static str>,
    pub reason: Option<&'static str>,
}

/// (label, heading, SMARTS). "acid" is resolved from the acid's side.
const GROUPS: &[(&str, &str, &str)] = &[
    ("carboxylic acid", "acid", "[CX3](=O)[OX2H1,OX1-]"),
    ("ester", "acid", "[CX3](=O)[OX2][#6]"),
    ("acid anhydride", "acid", "[CX3](=O)[OX2][CX3]=O"),
    ("acid halide", "acid", "[CX3](=O)[F,Cl,Br,I]"),
    ("acyl peroxide", "acid", "[CX3](=O)[OX2][OX2][CX3]=O"),
    ("amide", "2924", "[CX3](=O)[NX3]"),
    ("urea or carbamate", "2924", "[NX3]C(=O)[NX3,OX2]"),
    ("imide", "2925", "[CX3](=O)[NX3][CX3]=O"),
    ("imine or guanidine", "2925", "[CX3]=[NX2;!$(N~O);!$(N~N)]"),
    ("guanidine", "2925", "[NX3]C(=N)[NX3]"),
    ("nitrile", "2926", "[CX2]#[NX1]"),
    ("diazo or azo", "2927", "[#6][NX2]=[NX2][#6]"),
    ("diazonium or azide", "2927", "[NX2]=[N+]=[N-]"),
    ("hydrazine derivative", "2928", "[NX3][NX3]"),
    ("oxime or hydroxylamine", "2928", "[#6]=[NX2][OX2]"),
    ("hydroxylamine", "2928", "[NX3;!$(N=O)][OX2H,OX2][#6,#1]"),
    ("isocyanate", "2929", "[NX2]=C=O"),
    ("aldehyde", "2912", "[CX3H1](=O)[#6]"),
    ("formaldehyde", "2912", "[CX3H2]=O"),
    ("ketone", "2914", "[#6][CX3](=O)[#6]"),
    (
        "acetal",
        "2911",
        "[CX4;!$(C([OX2])([OX2])[OX2])]([OX2])[OX2]",
    ),
    ("phenol", "2907", "[OX2H,OX1-]c"),
    ("alcohol", "alcohol", "[OX2H,OX1-][CX4]"),
    ("epoxide", "2910", "[OX2r3]1[CX4r3][CX4r3]1"),
    (
        "ether",
        "2909",
        "[OX2;!r]([#6;!$(C=O);!$(C([OX2])[OX2])])[#6;!$(C=O);!$(C([OX2])[OX2])]",
    ),
    ("peroxide", "2909", "[#6;!$(C=O)][OX2][OX2]"),
    (
        "phosphoric ester",
        "2919",
        "[PX4](=O)([OX2,OX1-])([OX2,OX1-])[OX2][#6]",
    ),
    ("carbonate ester", "2920", "[#6][OX2]C(=O)[OX2][#6]"),
    ("nitrate or nitrite ester", "2920", "[#6][OX2][NX3](=O)=O"),
    ("nitrate or nitrite ester", "2920", "[#6][OX2][N+](=O)[O-]"),
    ("nitrite ester", "2920", "[#6][OX2][NX2]=O"),
    ("sulphate ester", "2920", "[#6][OX2][SX4](=O)(=O)[OX2,OX1-]"),
    ("phosphite", "2920", "[PX3]([OX2])([OX2])[OX2][#6]"),
    ("phosphite", "2920", "[PX4;H1](=O)([OX2][#6])[OX2][#6]"),
    (
        "amine",
        "2921",
        "[NX3,NX4+;!$(NC=O);!$(NC=N);!$(N=*);!$(NS=O);!$(N~N);!$(NO);!$(NP=O);!r;!$([NX4+]([#6])([#6])([#6])[#6])]",
    ),
    (
        "quaternary ammonium",
        "2923",
        "[NX4+]([#6])([#6])([#6])[#6]",
    ),
    ("nitro", "sulpho", "[NX3](=O)(=O)[#6]"),
    ("nitro", "sulpho", "[N+](=O)([O-])[#6]"),
    ("nitroso", "sulpho", "[#6][NX2]=O"),
    (
        "sulphonic acid",
        "sulpho",
        "[SX4](=O)(=O)([OX2H1,OX1-])[#6]",
    ),
    ("sulphonamide", "2935", "[#6][SX4](=O)(=O)[NX3]"),
    ("sulphone or sulphoxide", "2930", "[#6][SX4](=O)(=O)[#6]"),
    ("sulphoxide", "2930", "[#6][SX3](=O)[#6]"),
    ("organo-sulphur", "2930", "[SX2;!r]([#6])[#1,#6,#16]"),
    ("thiol", "2930", "[SX2H,SX1-][#6]"),
    ("thiocarbonyl", "2930", "[#6]=[SX1]"),
    ("organo-phosphorus", "2931", "[#15][#6]"),
    ("organo-silicon", "2931", "[#14][#6]"),
    ("silicon-oxygen", "2931", "[#14][OX2]"),
    // Explains the oxygen on phosphorus without pointing to a heading.
    ("phosphorus-oxygen", "explains", "[#15]~[#8]"),
    ("boron-carbon", "2931", "[#5][#6]"),
    ("boron-oxygen", "2931", "[#5][OX2]"),
    ("halogen on carbon", "2903", "[F,Cl,Br,I][#6]"),
    (
        "oxygen heterocycle",
        "2932",
        "[#8;r;!r3;!$([OX2](C=O)C=O);!$([OX2]C(=O)[OX2])]",
    ),
    (
        "nitrogen heterocycle",
        "2933",
        "[#7;r;!$(N(C=O)C=O);!$(NS(=O)(=O))]",
    ),
    ("sulphur heterocycle", "2934", "[#16;r]"),
];

/// (label, heading, matched atoms).
type Found = Vec<(&'static str, &'static str, Vec<usize>)>;

fn matches(smarts: &str, mol: &Molecule) -> Result<Vec<Vec<usize>>, Error> {
    let query = parse_smarts(smarts).map_err(|e| Error(format!("{smarts}: {e:?}")))?;
    Ok(
        find_match_atom_sets_perceived(&query, mol, &MatchConfig::default())
            .into_iter()
            .map(|set| set.into_iter().collect())
            .collect(),
    )
}

fn has(smarts: &str, mol: &Molecule) -> Result<bool, Error> {
    Ok(!matches(smarts, mol)?.is_empty())
}

/// The number of different atoms that start a match.
fn count(smarts: &str, mol: &Molecule) -> Result<usize, Error> {
    Ok(matches(smarts, mol)?.len())
}

pub(crate) fn outside(reason: &'static str) -> Reading {
    Reading {
        code: None,
        groups: Vec::new(),
        reason: Some(reason),
    }
}

fn parse(smiles: &str) -> Result<Molecule, Error> {
    let mut mol =
        chematic_smiles::parse(smiles).map_err(|e| Error(format!("invalid SMILES: {e}")))?;
    chematic_perception::aromatize(&mut mol);
    Ok(mol)
}

fn canonical(mol: &Molecule) -> String {
    chematic_smiles::canonical_smiles(mol)
}

/// Stereo marks do not separate any line this crate resolves by structure.
fn flat(smiles: &str) -> String {
    smiles
        .chars()
        .filter(|c| !matches!(c, '@' | '/' | '\\'))
        .collect()
}

/// The uncharged form of an anion or ammonium salt, so that it takes the same
/// line as the acid or base.
fn neutral(fragment: &str) -> String {
    // The charges of a nitro group or nitrate ester are part of the group.
    if ["[N+](=O)[O-]", "[N+]([O-])", "[O-][N+]"]
        .iter()
        .any(|nitro| fragment.contains(nitro))
    {
        return fragment.to_owned();
    }
    fragment
        .replace("[O-]", "O")
        .replace("[S-]", "S")
        .replace("[NH3+]", "N")
        .replace("[NH2+]", "N")
        .replace("[NH+]", "N")
}

fn has_carbon(mol: &Molecule) -> bool {
    mol.atoms().any(|(_, a)| a.element.symbol() == "C")
}

fn is_element(mol: &Molecule, index: usize, symbol: &str) -> bool {
    mol.atoms()
        .any(|(i, a)| i.0 as usize == index && a.element.symbol() == symbol)
}

/// (neighbour, bond order) of one atom.
fn neighbours(mol: &Molecule, index: usize) -> impl Iterator<Item = (usize, BondOrder)> + '_ {
    mol.bonds().filter_map(move |(_, b)| {
        let (a, z) = (b.atom1.0 as usize, b.atom2.0 as usize);
        if a == index {
            Some((z, b.order))
        } else {
            (z == index).then_some((a, b.order))
        }
    })
}

/// The carbon of a C(=O) among the atoms of an acid or ester match.
fn carbonyls(mol: &Molecule, atoms: &[usize]) -> Vec<usize> {
    atoms
        .iter()
        .copied()
        .filter(|&a| {
            is_element(mol, a, "C")
                && neighbours(mol, a)
                    .any(|(n, order)| order == BondOrder::Double && is_element(mol, n, "O"))
        })
        .collect()
}

/// The atoms on the acid's side of its single-bonded oxygen or halogen, not
/// crossing into the acid that esterifies one of its hydroxyls.
fn acid_side(mol: &Molecule, start: usize, acids: &[usize]) -> BTreeSet<usize> {
    let barrier: Vec<usize> = neighbours(mol, start)
        .filter(|&(n, order)| order == BondOrder::Single && is_element(mol, n, "O"))
        .map(|(n, _)| n)
        .collect();
    let mut side = BTreeSet::from([start]);
    let mut queue = vec![start];
    while let Some(atom) = queue.pop() {
        for (next, order) in neighbours(mol, atom) {
            let esterifying = order == BondOrder::Single
                && next != start
                && acids.contains(&next)
                && is_element(mol, atom, "O");
            if !barrier.contains(&next) && !esterifying && side.insert(next) {
                queue.push(next);
            }
        }
    }
    side
}

/// The acids' own atoms, without what lies beyond any of their single-bonded
/// oxygens.
fn acid_skeleton(mol: &Molecule, acids: &[usize]) -> BTreeSet<usize> {
    let barrier: BTreeSet<usize> = acids
        .iter()
        .flat_map(|&a| neighbours(mol, a))
        .filter(|&(n, order)| order == BondOrder::Single && is_element(mol, n, "O"))
        .map(|(n, _)| n)
        .collect();
    let mut side: BTreeSet<usize> = acids.iter().copied().collect();
    let mut queue: Vec<usize> = acids.to_vec();
    while let Some(atom) = queue.pop() {
        for (next, _) in neighbours(mol, atom) {
            if !barrier.contains(&next) && side.insert(next) {
                queue.push(next);
            }
        }
    }
    side
}

/// Which oxygen functions the acid's side carries.
#[derive(Default)]
struct SideFunctions {
    alcohol: bool,
    phenol: bool,
    carbonyl: bool,
    other: bool,
}

fn side_functions(
    mol: &Molecule,
    side: &BTreeSet<usize>,
    acids: &[usize],
    found: &Found,
) -> SideFunctions {
    let mut result = SideFunctions::default();
    for (label, _, atoms) in found {
        let inside = atoms
            .iter()
            .any(|&a| side.contains(&a) && !is_element(mol, a, "C"));
        if !inside {
            continue;
        }
        match *label {
            "alcohol" => result.alcohol = true,
            "phenol" => result.phenol = true,
            "ketone" | "aldehyde" => result.carbonyl = true,
            "ether" | "acetal" | "peroxide" => result.other = true,
            _ => {}
        }
    }
    // A hydroxyl esterified by another acid still is a hydroxyl function.
    for &carbon in side {
        if !is_element(mol, carbon, "C") {
            continue;
        }
        for (o, _) in neighbours(mol, carbon) {
            if !is_element(mol, o, "O") || !side.contains(&o) || acids.contains(&carbon) {
                continue;
            }
            let esterified = neighbours(mol, o)
                .any(|(c, _)| c != carbon && acids.contains(&c) && !side.contains(&c));
            if esterified {
                let aromatic =
                    neighbours(mol, carbon).any(|(_, order)| order == BondOrder::Aromatic);
                if aromatic {
                    result.phenol = true;
                } else {
                    result.alcohol = true;
                }
            }
        }
    }
    result
}

fn acid_heading(
    mol: &Molecule,
    start: usize,
    acids: &[usize],
    found: &Found,
) -> Result<&'static str, Error> {
    let side = acid_side(mol, start, acids);
    let functions = side_functions(mol, &side, acids, found);
    let cyclic = matches("[R]", mol)?
        .iter()
        .flatten()
        .any(|a| side.contains(a));
    let unsaturated = side.iter().any(|&a| {
        is_element(mol, a, "C")
            && neighbours(mol, a).any(|(n, order)| {
                matches!(order, BondOrder::Double | BondOrder::Triple) && is_element(mol, n, "C")
            })
    });
    Ok(
        if functions.alcohol || functions.phenol || functions.carbonyl || functions.other {
            "2918"
        } else if acids.iter().filter(|a| side.contains(a)).count() > 1 {
            "2917"
        } else if cyclic || unsaturated {
            "2916"
        } else {
            "2915"
        },
    )
}

/// Every recognised group, or `None` when a heteroatom is left unexplained.
fn groups_of(mol: &Molecule, hetero: &BTreeSet<usize>) -> Result<Option<Found>, Error> {
    let mut found = Found::new();
    let mut explained = BTreeSet::new();
    for &(label, heading, smarts) in GROUPS {
        for atoms in matches(smarts, mol)? {
            explained.extend(atoms.iter().copied());
            found.push((label, heading, atoms));
        }
    }
    Ok(hetero
        .iter()
        .all(|a| explained.contains(a))
        .then_some(found))
}

/// The headings the groups point to; never empty.
fn headings_of(mol: &Molecule, found: &Found, ring: bool) -> Result<BTreeSet<&'static str>, Error> {
    let labelled = |label: &str| found.iter().any(|f| f.0 == label);
    let oxygen_functions = ["alcohol", "phenol", "ketone", "aldehyde", "ether"]
        .iter()
        .any(|l| labelled(l));
    let acids: Vec<usize> = found
        .iter()
        .filter(|f| f.1 == "acid")
        .flat_map(|f| carbonyls(mol, &f.2))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut headings = BTreeSet::new();
    let mut substituent_2904 = false;
    let mut halogen = false;
    for &(label, heading, _) in found {
        let heading = match heading {
            "acid" | "explains" => continue,
            "sulpho" => {
                substituent_2904 = true;
                continue;
            }
            "2903" => {
                halogen = true;
                continue;
            }
            "alcohol" if ring => "2906",
            "alcohol" => "2905",
            // Amines that also carry an oxygen function.
            _ if label == "amine" && (oxygen_functions || !acids.is_empty()) => "2922",
            h => h,
        };
        headings.insert(heading);
    }
    // An ester is named after its acid (note 5), so only the acid's side counts.
    for &start in &acids {
        headings.insert(acid_heading(mol, start, &acids, found)?);
    }
    if headings.is_empty() {
        headings.insert(if substituent_2904 {
            "2904"
        } else if halogen {
            "2903"
        } else if ring {
            "2902"
        } else {
            "2901"
        });
    }
    // Chapter 29 note 3: the last heading in numerical order. Halogen, sulpho
    // and nitro derivatives of phenols and aldehydes have their own headings.
    let last = *headings.iter().next_back().expect("not empty");
    if (halogen || substituent_2904) && last == "2907" {
        headings.insert("2908");
    }
    if (halogen || substituent_2904) && last == "2912" {
        headings.insert("2913");
    }
    Ok(headings)
}

/// Molecules the structural rules must not judge.
fn special(mol: &Molecule) -> Result<Option<&'static str>, Error> {
    const STEROID: &str = "[#6]1~[#6]~[#6]~[#6]2~[#6](~[#6]1)~[#6]~[#6]~[#6]1~[#6]~2~[#6]~[#6]~[#6]2~[#6]~1~[#6]~[#6]~[#6]2";
    if has(STEROID, mol)? {
        return Ok(Some(
            "a steroid skeleton: check 29.36 to 29.38 and 29.06 to 29.14",
        ));
    }
    let hydroxyl = count("[OX2H][CX4]", mol)?;
    let masked = has("[CX4]([OX2])[OX2;!$(OC=O)]", mol)? || has("[CX3H1]=O", mol)?;
    let chain_ketone = has("[CX4]([OX2H])[CX3](=O)[CX4][OX2H]", mol)?;
    if hydroxyl >= 3 && (masked || chain_ketone) {
        return Ok(Some(
            "a sugar, sugar derivative or glycoside: check 17.02, 29.36 to 29.41",
        ));
    }
    Ok(None)
}

struct Facts {
    carbons: usize,
    ring: bool,
    aromatic: bool,
    halogen: bool,
    nitro_or_sulpho: bool,
    unsaturated_cc: bool,
    hydroxyls: usize,
    phenols: usize,
}

fn facts(mol: &Molecule, found: &Found) -> Result<Facts, Error> {
    Ok(Facts {
        carbons: mol
            .atoms()
            .filter(|(_, a)| a.element.symbol() == "C")
            .count(),
        ring: has("[R]", mol)?,
        aromatic: has("a", mol)?,
        halogen: has("[F,Cl,Br,I]", mol)?,
        nitro_or_sulpho: found.iter().any(|f| f.1 == "sulpho"),
        unsaturated_cc: has("C=C", mol)? || has("C#C", mol)?,
        hydroxyls: count("[OX2H,OX1-][#6]", mol)?,
        phenols: count("[OX2H,OX1-]c", mol)?,
    })
}

/// Whether the acids' own side carries nothing but carbon, hydrogen and the
/// carbonyl oxygens: the acid itself, its salts and its esters. A line naming an
/// acid does not take its halides or its halogenated, sulphonated or nitrated
/// derivatives when the series has an "other" line (subheading note 1).
fn is_unsubstituted(mol: &Molecule, side: &BTreeSet<usize>, acids: &[usize]) -> bool {
    side.iter().all(|&a| {
        is_element(mol, a, "C")
            || is_element(mol, a, "H")
            || is_element(mol, a, "O") && neighbours(mol, a).any(|(n, _)| acids.contains(&n))
    })
}

/// Mono-, di- or trichloroacetic acid, its salts and esters: chlorine and no
/// other substituent, on the methyl carbon and not on the carbonyl.
fn is_chloroacetic(mol: &Molecule, side: &BTreeSet<usize>, acids: &[usize]) -> bool {
    let substituents: Vec<usize> = side
        .iter()
        .copied()
        .filter(|&a| !["C", "H", "O"].iter().any(|e| is_element(mol, a, e)))
        .collect();
    !substituents.is_empty()
        && substituents.iter().all(|&a| {
            is_element(mol, a, "Cl") && neighbours(mol, a).all(|(n, _)| !acids.contains(&n))
        })
}

/// Unbranched chains of the acids that lines name together with their esters.
const PALMITIC: &str =
    "[CX3](=O)[CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH3]";
const STEARIC: &str = "[CX3](=O)[CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH3]";
const OLEIC: &str = "[CX3](=O)CCCCCCCC=CCCCCCCCC";
const LINOLEIC: &str = "[CX3](=O)CCCCCCCC=CCC=CCCCCC";
const LINOLENIC: &str = "[CX3](=O)CCCCCCCC=CCC=CCC=CCC";
const OXALIC: &str = "[CX3](=O)[CX3]=O";
const ADIPIC: &str = "[CX3](=O)[CH2][CH2][CH2][CH2][CX3]=O";
const AZELAIC: &str = "[CX3](=O)[CH2][CH2][CH2][CH2][CH2][CH2][CH2][CX3]=O";
const SEBACIC: &str = "[CX3](=O)[CH2][CH2][CH2][CH2][CH2][CH2][CH2][CH2][CX3]=O";

/// The subheading of an acid heading, where the form of the compound decides it.
fn acid_subheading(
    heading: &str,
    mol: &Molecule,
    f: &Facts,
    found: &Found,
    salt: bool,
) -> Result<Option<&'static str>, Error> {
    let labelled = |label: &str| found.iter().any(|x| x.0 == label);
    let ester = labelled("ester");
    // Carbons of the acid's side, for a single acid group.
    let acids: BTreeSet<usize> = found
        .iter()
        .filter(|x| x.1 == "acid")
        .flat_map(|x| carbonyls(mol, &x.2))
        .collect();
    let all: Vec<usize> = acids.iter().copied().collect();
    // Whether the line's ring split applies is decided by the acid's own side:
    // a ring in an ester's alcohol does not make the acid cyclic.
    let in_side = acid_skeleton(mol, &all);
    let in_acid = |smarts: &str| -> Result<bool, Error> {
        Ok(matches(smarts, mol)?
            .iter()
            .flatten()
            .any(|a| in_side.contains(a)))
    };
    let (ring, aromatic) = (in_acid("[R]")?, in_acid("a")?);
    let plain = is_unsubstituted(mol, &in_side, &all);
    let skeleton_carbons = in_side.iter().filter(|&&a| is_element(mol, a, "C")).count();
    let side_carbons = match acids.iter().next() {
        Some(&start) if acids.len() == 1 => Some(
            acid_side(mol, start, &all)
                .into_iter()
                .filter(|&a| is_element(mol, a, "C"))
                .count(),
        ),
        _ => None,
    };
    Ok(match heading {
        "2915" => match side_carbons {
            Some(2) if is_chloroacetic(mol, &in_side, &all) => Some("291540"),
            Some(_) if !plain => Some("291590"),
            Some(1) if ester => Some("291513"),
            Some(1) if salt => Some("291512"),
            Some(2) if ester => Some("291539"),
            Some(2) if salt => Some("291529"),
            Some(3) => Some("291550"),
            Some(4 | 5) => Some("291560"),
            Some(16) if in_acid(PALMITIC)? => Some("291570"),
            Some(18) if in_acid(STEARIC)? => Some("291570"),
            Some(_) => Some("291590"),
            None => None,
        },
        "2916" if !ring => match side_carbons {
            Some(3) if ester && plain && in_acid("C=CC=O")? => Some("291612"),
            Some(4) if ester && plain && in_acid("C=C([CH3])C=O")? => Some("291614"),
            Some(18) if plain && (in_acid(OLEIC)? || in_acid(LINOLEIC)? || in_acid(LINOLENIC)?) => {
                Some("291615")
            }
            Some(_) if !labelled("acid anhydride") => Some("291619"),
            _ => None,
        },
        "2916" if !aromatic => Some("291620"),
        "2916" => {
            if has("c[CX3](=O)[OX2,OX1-]", mol)? && side_carbons == Some(7) && plain {
                Some("291631")
            } else if has("c[CX4H2][CX3](=O)", mol)? && side_carbons == Some(8) && plain && !ester {
                Some("291634")
            } else {
                Some("291639")
            }
        }
        "2917" if !ring => Some(match skeleton_carbons {
            2 if plain && in_acid(OXALIC)? => "291711",
            6 if plain && in_acid(ADIPIC)? => "291712",
            9 if plain && in_acid(AZELAIC)? => "291713",
            10 if plain && in_acid(SEBACIC)? => "291713",
            _ => "291719",
        }),
        "2917" if !aromatic => Some("291720"),
        "2917" => {
            if ester && plain && skeleton_carbons == 8 && has("c(C(=O)O)c(C(=O)O)", mol)? {
                // Orthophthalates: dioctyl and dinonyl or didecyl are named.
                let diester = has("c(C(=O)O[#6])c(C(=O)O[#6])", mol)?;
                match f.carbons {
                    _ if !diester => Some("291734"),
                    24 => Some("291732"),
                    26 | 28 => Some("291733"),
                    _ => Some("291734"),
                }
            } else {
                Some("291739")
            }
        }
        "2918" => {
            let acids: Vec<usize> = acids.iter().copied().collect();
            let mut alcohol = false;
            let mut phenol = false;
            let mut carbonyl = false;
            let mut other = false;
            for &a in &acids {
                let s = side_functions(mol, &acid_side(mol, a, &acids), &acids, found);
                alcohol |= s.alcohol;
                phenol |= s.phenol;
                carbonyl |= s.carbonyl;
                other |= s.other;
            }
            match (alcohol, phenol, carbonyl, other) {
                // Named hydroxy acids and their salts and esters are read from
                // the list; other esters may belong to one of those lines.
                (true, false, false, false) if !ester => Some("291819"),
                (false, true, false, false) if !ester => Some("291829"),
                (false, false, true, false) => Some("291830"),
                (false, false, false, true) => Some("291899"),
                _ => None,
            }
        }
        _ => None,
    })
}

/// The "other" line a whole split leaves once its named compounds are excluded.
fn subheading(
    heading: &str,
    mol: &Molecule,
    found: &Found,
    salt: bool,
) -> Result<Option<&'static str>, Error> {
    let f = facts(mol, found)?;
    let labelled = |label: &str| found.iter().any(|x| x.0 == label);
    Ok(match heading {
        "2901" if !f.unsaturated_cc => Some("290110"),
        "2901" if f.carbons == 4 && count("C=C", mol)? == 2 && !has("C#C", mol)? => Some("290123"),
        "2901" => Some("290129"),
        "2902" if !f.aromatic => Some("290219"),
        "2902" => Some("290290"),
        "2905" if f.halogen || f.nitro_or_sulpho => Some("290559"),
        "2905" => match f.hydroxyls {
            // Hexitols differ only in stereochemistry, so they are not read.
            h if h >= 3 && h == f.carbons && f.carbons == 6 => None,
            h if h >= 3 => Some("290549"),
            2 => Some("290539"),
            _ if f.unsaturated_cc && f.carbons == 10 => None,
            _ if f.unsaturated_cc => Some("290529"),
            _ if f.carbons == 4 => Some("290514"),
            _ if f.carbons == 8 => Some("290516"),
            _ => Some("290519"),
        },
        "2906" if f.aromatic => Some("290629"),
        "2906" if has("C1(C)CCCCC1O", mol)? || has("CC1CCC(O)CC1", mol)? => None,
        "2906" => Some("290619"),
        "2907" if f.phenols >= 2 => Some("290729"),
        "2907" if f.hydroxyls > f.phenols => Some("290729"),
        "2907" => match f.carbons {
            8 => Some("290719"),
            14 | 15 => None,
            _ => Some("290719"),
        },
        "2908" if f.nitro_or_sulpho => Some("290899"),
        "2908" => Some("290819"),
        "2909" if labelled("peroxide") => Some("290960"),
        "2909" if labelled("phenol") => Some("290950"),
        "2909" if labelled("alcohol") => {
            // Monoalkyl ethers of ethylene or diethylene glycol.
            let monoalkyl = !f.ring
                && f.hydroxyls == 1
                && !f.unsaturated_cc
                && !f.halogen
                && match count("[#8]", mol)? {
                    2 => has("[OX2H][CH2][CH2]O[#6]", mol)?,
                    3 => has("[OX2H][CH2][CH2]O[CH2][CH2]O[#6]", mol)?,
                    _ => false,
                };
            Some(if monoalkyl { "290944" } else { "290949" })
        }
        "2909" if f.aromatic => Some("290930"),
        "2909" if f.ring => Some("290920"),
        "2909" => Some("290919"),
        "2910" => Some("291090"),
        "2912" => {
            if labelled("phenol") || labelled("alcohol") || labelled("ether") {
                Some("291249")
            } else if f.ring {
                Some("291229")
            } else {
                Some("291219")
            }
        }
        "2914" => {
            if f.halogen || f.nitro_or_sulpho {
                Some("291479")
            } else if labelled("alcohol") || labelled("aldehyde") {
                Some("291440")
            } else if labelled("phenol") || labelled("ether") {
                Some("291450")
            } else if has("C1(=O)C=CC(=O)C=C1", mol)? || has("O=C1C=CC(=O)c2ccccc12", mol)? {
                Some("291469")
            } else if f.aromatic {
                Some("291439")
            } else if f.ring {
                Some("291429")
            } else {
                Some("291419")
            }
        }
        "2915" | "2916" | "2917" | "2918" => acid_subheading(heading, mol, &f, found, salt)?,
        "2919" => Some("291990"),
        "2921" if !f.aromatic => {
            if f.ring {
                Some("292130")
            } else if count("[NX3,NX4+]", mol)? >= 2 {
                Some("292129")
            } else {
                Some("292119")
            }
        }
        "2922" => {
            let amino_acid = labelled("carboxylic acid")
                && !["alcohol", "phenol", "ketone", "aldehyde", "ether"]
                    .iter()
                    .any(|l| labelled(l));
            amino_acid.then_some("292249")
        }
        "2923" if !labelled("organo-phosphorus") && !labelled("phosphoric ester") => Some("292390"),
        "2924" if !f.ring => Some("292419"),
        "2924" if labelled("urea or carbamate") => None,
        "2924" => Some("292429"),
        "2926" => Some("292690"),
        "2930" => {
            if has("[NX3]C(=S)[SX2,SX1-]", mol)? || has("[NX3]C(=O)[SX2,SX1-]", mol)? {
                if has("SSC(=S)", mol)? {
                    Some("293030")
                } else {
                    Some("293020")
                }
            } else {
                Some("293090")
            }
        }
        _ => None,
    })
}

/// Reads a SMILES. A salt or hydrate is read as its one organic part (chapter
/// 29 note 5(C)).
pub(crate) fn read(smiles: &str, aqueous: bool) -> Result<Reading, Error> {
    // Errors in any part are reported, not only in the organic one.
    let whole = parse(smiles)?;
    if let Some(reading) =
        inorganic::by_element(&whole).or_else(|| inorganic::read(&whole, aqueous))
    {
        return Ok(reading);
    }
    let fragments: Vec<&str> = smiles.split('.').collect();
    let mut organic: Vec<(String, Molecule)> = Vec::new();
    let mut counter_ions = 0;
    for fragment in &fragments {
        let Ok(mol) = parse(fragment) else {
            return Ok(outside("a structure with bonds across its parts"));
        };
        if !has_carbon(&mol) {
            counter_ions += 1;
            continue;
        }
        let plain = neutral(fragment);
        let mol = parse(&plain)?;
        let key = canonical(&mol);
        if organic.iter().all(|(k, _)| *k != key) {
            organic.push((key, mol));
        }
    }
    let salt = counter_ions > 0 || smiles.contains("[O-]") && !smiles.contains("[N+]");
    let mol = match organic.len() {
        1 => &organic[0].1,
        _ => return Ok(outside("an adduct or mixture of several organic parts")),
    };
    analyse(mol, salt)
}

fn analyse(mol: &Molecule, salt: bool) -> Result<Reading, Error> {
    let mut hetero = BTreeSet::new();
    for (index, atom) in mol.atoms() {
        match atom.element.symbol() {
            "C" | "H" => {}
            "O" | "N" | "S" | "F" | "Cl" | "Br" | "I" | "P" | "Si" | "B" => {
                hetero.insert(index.0 as usize);
            }
            _ => return Ok(outside("an element these rules do not read")),
        }
    }
    if mol.bonds().any(|(_, b)| b.order == BondOrder::Zero) {
        return Ok(outside("a coordination compound"));
    }
    let key = flat(&canonical(mol));
    for &(listed, smiles) in VITAMINS {
        if flat(&canonical(&parse(smiles)?)) == key {
            return Ok(Reading {
                code: Some(listed.to_owned()),
                groups: vec!["vitamin"],
                reason: None,
            });
        }
    }
    if let Some(reason) = special(mol)? {
        return Ok(outside(reason));
    }
    let ring = has("[R]", mol)?;
    let Some(found) = groups_of(mol, &hetero)? else {
        return Ok(outside("a group these rules do not recognise"));
    };
    let headings = headings_of(mol, &found, ring)?;
    let heading = *headings.iter().next_back().expect("not empty");
    if has("[#15]", mol)?
        && !["2919", "2920", "2931"]
            .iter()
            .any(|h| headings.contains(h))
    {
        return Ok(outside("a phosphorus group these rules do not recognise"));
    }
    let mut code = None;
    for &(listed, smiles) in NAMED {
        if listed.starts_with(heading) && flat(&canonical(&parse(smiles)?)) == key {
            code = Some(listed);
            break;
        }
    }
    let code = match code {
        // Lines that name the acid alone give its salts another line.
        Some("291511") if salt => "291512",
        Some("291521") if salt => "291529",
        Some("291812") if salt => "291813",
        Some("291814") if salt => "291815",
        Some(code) => code,
        None => subheading(heading, mol, &found, salt)?.unwrap_or(heading),
    };
    let mut groups: Vec<_> = found.iter().map(|f| f.0).collect();
    groups.sort_unstable();
    groups.dedup();
    Ok(Reading {
        code: Some(code.to_owned()),
        groups,
        reason: None,
    })
}
