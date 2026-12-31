//! Lines of chapter 28 read from a formula: which cations, which anions, how
//! many. A compound these rules do not know has no answer, because a double
//! salt or an unusual anion can belong to another heading.
use crate::structure::{Reading, outside};
use chematic_core::{BondOrder, Molecule, implicit_hcount};
use std::collections::{BTreeMap, BTreeSet};

const NONMETALS: &[&str] = &[
    "H", "B", "C", "N", "O", "F", "Si", "P", "S", "Cl", "As", "Se", "Br", "Te", "I", "He", "Ne",
    "Ar", "Kr", "Xe",
];
const PRECIOUS: &[&str] = &["Ag", "Au", "Pt", "Pd", "Rh", "Ir", "Os", "Ru"];
const RARE_EARTHS: &[&str] = &[
    "Sc", "Y", "La", "Ce", "Pr", "Nd", "Sm", "Eu", "Gd", "Tb", "Dy", "Ho", "Er", "Tm", "Yb", "Lu",
];
const RADIOACTIVE: &[&str] = &[
    "Tc", "Pm", "Po", "At", "Rn", "Fr", "Ra", "Ac", "Th", "Pa", "U", "Np", "Pu", "Am", "Cm", "Bk",
    "Cf", "Es", "Fm", "Md", "No", "Lr",
];
const HALOGENS: &[&str] = &["F", "Cl", "Br", "I"];
const ALKALI: &[&str] = &["Li", "Na", "K", "Rb", "Cs"];
const ALKALINE_EARTH: &[&str] = &["Ca", "Sr", "Ba"];
/// Metals whose oxide forms a salt with a stronger base (heading 28.41).
const OXOMETALS: &[&str] = &[
    "V", "Al", "Ti", "Fe", "Zn", "Sn", "Sb", "Nb", "Ta", "Zr", "Ge", "Bi", "Co",
];

/// Uncharged compounds without a metal, by formula (elements in alphabetical
/// order).
#[rustfmt::skip]
const MOLECULES: &[(&str, &str, &str)] = &[
    ("Cl2", "280110", "chlorine"), ("I2", "280120", "iodine"),
    ("F2", "280130", "fluorine"), ("Br2", "280130", "bromine"),
    ("H2", "280410", "hydrogen"), ("Ar", "280421", "argon"),
    ("He", "280429", "rare gas"), ("Ne", "280429", "rare gas"),
    ("Kr", "280429", "rare gas"), ("Xe", "280429", "rare gas"),
    ("N2", "280430", "nitrogen"), ("O2", "280440", "oxygen"),
    ("B", "280450", "boron"), ("Te", "280450", "tellurium"),
    ("Si", "2804", "silicon"), ("P", "280470", "phosphorus"), ("P4", "280470", "phosphorus"),
    ("As", "280480", "arsenic"), ("As4", "280480", "arsenic"),
    ("Se", "280490", "selenium"), ("Se8", "280490", "selenium"),
    ("ClH", "280610", "hydrogen chloride"), ("ClHO3S", "280620", "chlorosulphuric acid"),
    ("H2O4S", "280700", "sulphuric acid"), ("H2O7S2", "280700", "oleum"),
    ("HNO3", "280800", "nitric acid"),
    ("O5P2", "280910", "diphosphorus pentaoxide"), ("O10P4", "280910", "diphosphorus pentaoxide"),
    ("H3O4P", "280920", "phosphoric acid"), ("H4O7P2", "280920", "polyphosphoric acid"),
    ("H5O10P3", "280920", "polyphosphoric acid"),
    ("B2O3", "281000", "boron oxide"), ("BH3O3", "281000", "boric acid"), ("BHO2", "281000", "boric acid"),
    ("FH", "281111", "hydrogen fluoride"), ("CHN", "281112", "hydrogen cyanide"),
    ("BrH", "281119", "inorganic acid"), ("HI", "281119", "inorganic acid"),
    ("H2S", "281119", "inorganic acid"), ("H2Se", "281119", "inorganic acid"),
    ("ClHO", "281119", "inorganic acid"), ("ClHO3", "281119", "inorganic acid"),
    ("ClHO4", "281119", "inorganic acid"), ("BrHO3", "281119", "inorganic acid"),
    ("HIO3", "281119", "inorganic acid"), ("HIO4", "281119", "inorganic acid"),
    ("H5IO6", "281119", "inorganic acid"), ("H3NO3S", "281119", "sulphamic acid"),
    ("H2O3Se", "281119", "inorganic acid"), ("H2O4Se", "281119", "inorganic acid"),
    ("H6O6Te", "281119", "inorganic acid"), ("AsH3O4", "281119", "inorganic acid"),
    ("H3O3P", "281119", "inorganic acid"), ("H3O2P", "281119", "inorganic acid"),
    ("F6H2Si", "281119", "inorganic acid"), ("BF4H", "281119", "inorganic acid"),
    ("F6HP", "281119", "inorganic acid"),
    ("CO2", "281121", "carbon dioxide"), ("O2Si", "281122", "silicon dioxide"),
    ("CO", "281129", "non-metal oxide"), ("N2O", "281129", "non-metal oxide"),
    ("NO", "281129", "non-metal oxide"), ("NO2", "281129", "non-metal oxide"),
    ("N2O4", "281129", "non-metal oxide"), ("O2S", "281129", "non-metal oxide"),
    ("O3S", "281129", "non-metal oxide"), ("O2Se", "281129", "non-metal oxide"),
    ("O2Te", "281129", "non-metal oxide"), ("As2O3", "281129", "non-metal oxide"),
    ("As4O6", "281129", "non-metal oxide"), ("As2O5", "281129", "non-metal oxide"),
    ("ClO2", "281129", "non-metal oxide"), ("I2O5", "281129", "non-metal oxide"),
    ("CCl2O", "281211", "phosgene"), ("Cl3OP", "281212", "phosphorus oxychloride"),
    ("Cl3P", "281213", "phosphorus trichloride"), ("Cl5P", "281214", "phosphorus pentachloride"),
    ("Cl2S2", "281215", "sulphur monochloride"), ("Cl2S", "281216", "sulphur dichloride"),
    ("Cl2OS", "281217", "thionyl chloride"),
    ("CS2", "281310", "carbon disulphide"), ("P2S5", "281390", "non-metal sulphide"),
    ("P4S10", "281390", "non-metal sulphide"), ("P4S3", "281390", "non-metal sulphide"),
    ("S2Si", "281390", "non-metal sulphide"), ("As2S3", "281390", "non-metal sulphide"),
    ("As4S4", "281390", "non-metal sulphide"), ("S2Se", "281390", "non-metal sulphide"),
    ("H4N2", "282510", "hydrazine"), ("H3NO", "282510", "hydroxylamine"),
    ("H2O2", "284700", "hydrogen peroxide"),
    ("CSi", "284920", "silicon carbide"), ("CB4", "284990", "boron carbide"),
    ("H4Si", "285000", "hydride"), ("H6Si2", "285000", "hydride"), ("B2H6", "285000", "hydride"),
    ("AsH3", "285000", "hydride"), ("BN", "285000", "nitride"), ("N4Si3", "285000", "nitride"),
    ("HN3", "285000", "azide"),
    ("CClN", "285310", "cyanogen chloride"), ("CH2N2", "285390", "cyanamide"),
];

/// A connected part without metals, once the bonds to metals are cut.
#[derive(Debug, Default)]
struct Part {
    elements: BTreeMap<&'static str, usize>,
    hydrogens: usize,
    charge: i32,
    /// Hydrogen on phosphorus tells a phosphonate from a phosphate.
    hydrogen_on_phosphorus: bool,
    lone_pair_phosphorus: bool,
    peroxide: bool,
}

fn formula(elements: &BTreeMap<&'static str, usize>, hydrogens: usize) -> String {
    let mut all = elements.clone();
    if hydrogens > 0 {
        all.insert("H", hydrogens);
    }
    all.iter()
        .map(|(e, n)| {
            if *n == 1 {
                (*e).to_owned()
            } else {
                format!("{e}{n}")
            }
        })
        .collect()
}

impl Part {
    fn anion(&self) -> String {
        formula(&self.elements, 0)
    }
    fn has(&self, element: &str) -> bool {
        self.elements.contains_key(element)
    }
}

struct Compound {
    /// Atoms of each metal.
    metals: BTreeMap<&'static str, usize>,
    metal_hydrogens: usize,
    parts: Vec<Part>,
}

/// `None` when a bond leaves nothing to count, as in a coordination bond.
fn take_apart(mol: &Molecule) -> Option<Compound> {
    let atoms: Vec<_> = mol.atoms().collect();
    let metal = |i: usize| !NONMETALS.contains(&atoms[i].1.element.symbol());
    let mut group: Vec<usize> = (0..atoms.len()).collect();
    let mut charge: Vec<i32> = atoms.iter().map(|(_, a)| i32::from(a.charge)).collect();
    let mut bonds = vec![0i32; atoms.len()];
    let mut peroxide = BTreeSet::new();
    for (_, b) in mol.bonds() {
        let (a, z) = (b.atom1.0 as usize, b.atom2.0 as usize);
        let order = match b.order {
            BondOrder::Single | BondOrder::Up | BondOrder::Down => 1,
            BondOrder::Double => 2,
            BondOrder::Triple => 3,
            _ => return None,
        };
        if metal(a) != metal(z) {
            let (m, x) = if metal(a) { (a, z) } else { (z, a) };
            charge[m] += order;
            charge[x] -= order;
            continue;
        }
        bonds[a] += order;
        bonds[z] += order;
        if [a, z].iter().all(|&i| atoms[i].1.element.symbol() == "O") {
            peroxide.insert(a);
        }
        let (from, to) = (group[a], group[z]);
        for g in &mut group {
            if *g == from {
                *g = to;
            }
        }
    }
    let mut compound = Compound {
        metals: BTreeMap::new(),
        metal_hydrogens: 0,
        parts: Vec::new(),
    };
    let mut parts: BTreeMap<usize, Part> = BTreeMap::new();
    for (i, (index, atom)) in atoms.iter().enumerate() {
        let symbol = atom.element.symbol();
        let hydrogens = usize::from(implicit_hcount(mol, *index));
        if metal(i) {
            *compound.metals.entry(symbol).or_default() += 1;
            compound.metal_hydrogens += hydrogens;
            continue;
        }
        let part = parts.entry(group[i]).or_default();
        part.charge += charge[i];
        part.peroxide |= peroxide.contains(&i);
        if symbol == "H" {
            part.hydrogens += 1;
            continue;
        }
        part.hydrogens += hydrogens;
        *part.elements.entry(symbol).or_default() += 1;
        if symbol == "P" {
            part.hydrogen_on_phosphorus |= hydrogens > 0;
            part.lone_pair_phosphorus |= bonds[i] + hydrogens as i32 == 3;
        }
    }
    compound.parts = parts.into_values().collect();
    Some(compound)
}

fn line(code: &str, group: &'static str) -> Reading {
    Reading {
        code: Some(code.to_owned()),
        groups: vec![group],
        reason: None,
    }
}

/// Section VI note 1: compounds of these elements stay in their own headings,
/// organic or not.
pub(crate) fn by_element(mol: &Molecule) -> Option<Reading> {
    let elements: BTreeSet<&str> = mol.atoms().map(|(_, a)| a.element.symbol()).collect();
    let alone = elements.len() == 1;
    if mol.atoms().any(|(_, a)| a.isotope.is_some()) {
        return Some(outside("a stated isotope: see 28.44 and 28.45"));
    }
    if elements.iter().any(|e| RADIOACTIVE.contains(e)) {
        return Some(line("2844", "radioactive element"));
    }
    let precious: Vec<_> = elements.iter().filter(|e| PRECIOUS.contains(e)).collect();
    let rare = elements.iter().filter(|e| RARE_EARTHS.contains(e)).count();
    let mercury = elements.contains("Hg");
    if usize::from(!precious.is_empty()) + usize::from(rare > 0) + usize::from(mercury) > 1 {
        return Some(outside("elements of several of 28.43, 28.46 and 28.52"));
    }
    if let Some(first) = precious.first() {
        if alone {
            return Some(outside("a precious metal: see chapter 71"));
        }
        let code = match (precious.len(), **first) {
            (1, "Ag") if is_silver_nitrate(mol) => "284321",
            (1, "Ag") => "284329",
            (1, "Au") => "284330",
            (_, "Ag" | "Au") => "2843",
            _ => "284390",
        };
        return Some(line(code, "precious metal compound"));
    }
    if mercury {
        return Some(if alone {
            line("280540", "mercury")
        } else {
            line("285210", "mercury compound")
        });
    }
    if rare > 0 {
        return Some(if alone {
            line("280530", "rare-earth metal")
        } else if elements.contains("Ce") && rare == 1 {
            line("284610", "cerium compound")
        } else {
            line("284690", "rare-earth compound")
        });
    }
    None
}

fn is_silver_nitrate(mol: &Molecule) -> bool {
    take_apart(mol).is_some_and(|c| {
        c.metals.len() == 1
            && c.parts
                .iter()
                .all(|p| p.anion() == "NO3" && p.hydrogens == 0)
    })
}

/// Reads a compound without an organic part. `None`: it has one, so chapter 29
/// has to be looked at.
pub(crate) fn read(mol: &Molecule, aqueous: bool) -> Option<Reading> {
    let organic = |p: &Part| {
        let whole = formula(&p.elements, p.hydrogens);
        let molecule = p.charge == 0 && MOLECULES.iter().any(|m| m.0 == whole);
        let anion = match p.anion().as_str() {
            "CO3" => true,
            "CN" | "CNS" | "CNO" | "C" | "C2" => p.hydrogens == 0,
            _ => false,
        };
        p.has("C") && !molecule && !anion
    };
    let Some(compound) = take_apart(mol) else {
        let carbon = mol.atoms().any(|(_, a)| a.element.symbol() == "C");
        return (!carbon).then(|| outside("a coordination compound"));
    };
    if compound.parts.iter().any(organic) {
        return None;
    }
    let charge: i32 = mol.atoms().map(|(_, a)| i32::from(a.charge)).sum();
    if charge != 0 {
        return Some(outside("an ion, not a compound"));
    }
    Some(compound.read(aqueous))
}

impl Compound {
    fn read(mut self, aqueous: bool) -> Reading {
        // Water of crystallisation does not move a salt.
        let is_water = |p: &Part| p.charge == 0 && p.hydrogens == 2 && p.anion() == "O";
        let waters = self.parts.iter().filter(|p| is_water(p)).count();
        if waters == self.parts.len() && self.metals.is_empty() {
            return line("285390", "water");
        }
        self.parts.retain(|p| !is_water(p));
        if self.metals.is_empty() && self.cations().is_empty() {
            return self.molecule(aqueous);
        }
        if self.parts.is_empty() {
            return self.metal_alone();
        }
        self.salt(aqueous, waters > 0)
    }

    fn metal_alone(&self) -> Reading {
        if self.metal_hydrogens > 0 {
            return line("285000", "hydride");
        }
        let names: Vec<_> = self.metals.keys().copied().collect();
        match names.as_slice() {
            ["Na"] => line("280511", "alkali metal"),
            ["Ca"] => line("280512", "alkaline-earth metal"),
            [m] if ALKALI.contains(m) || ALKALINE_EARTH.contains(m) => {
                line("280519", "alkali or alkaline-earth metal")
            }
            _ => outside("a metal: see section XV"),
        }
    }

    fn molecule(self, aqueous: bool) -> Reading {
        let protons: usize = self
            .parts
            .iter()
            .filter(|p| p.elements.is_empty() && p.charge > 0)
            .map(|p| p.hydrogens)
            .sum();
        let mut rest: Vec<Part> = self
            .parts
            .into_iter()
            .filter(|p| !(p.elements.is_empty() && p.charge > 0))
            .collect();
        let Some(mut part) = rest.pop() else {
            return outside("no compound");
        };
        if !rest.is_empty() {
            return outside("a mixture or adduct of inorganic compounds");
        }
        part.hydrogens += protons;
        let formula = formula(&part.elements, part.hydrogens);
        if formula == "H3N" {
            return if aqueous {
                line("281420", "ammonia in water")
            } else {
                line("281410", "ammonia")
            };
        }
        if let Some((_, code, group)) = MOLECULES.iter().find(|m| m.0 == formula) {
            return line(code, group);
        }
        part.halide()
            .unwrap_or_else(|| outside("an inorganic compound these rules do not read"))
    }

    /// Kinds of cation: metals, ammonium and the bases of 2825.10.
    fn cations(&self) -> Vec<&'static str> {
        let mut result: Vec<&'static str> = self.metals.keys().copied().collect();
        for p in self.parts.iter().filter(|p| p.charge > 0) {
            match (p.anion().as_str(), p.hydrogens) {
                ("N", 4) => result.push("NH4"),
                ("N2", 5 | 6) | ("NO", 4) => result.push("hydrazine"),
                _ => {}
            }
        }
        result.dedup();
        result
    }

    fn salt(self, aqueous: bool, hydrated: bool) -> Reading {
        if self.metal_hydrogens > 0 {
            return outside("a mixed hydride these rules do not read");
        }
        let cations = self.cations();
        let ammonium = self
            .parts
            .iter()
            .filter(|p| p.charge > 0 && p.anion() == "N")
            .count();
        let (positive, anions): (Vec<Part>, Vec<Part>) =
            self.parts.into_iter().partition(|p| p.charge > 0);
        let known = positive.iter().all(|p| {
            matches!(
                (p.anion().as_str(), p.hydrogens),
                ("N", 4) | ("N2", 5 | 6) | ("NO", 4)
            )
        });
        if !known || anions.is_empty() {
            return outside("a cation these rules do not read");
        }
        // Percarbonate and the like carry hydrogen peroxide as a neutral part.
        let percarbonate = anions
            .iter()
            .all(|p| p.anion() == "CO3" || (p.anion() == "O2" && p.hydrogens == 2))
            && anions.iter().any(|p| p.anion() == "O2");
        if percarbonate && anions.iter().any(|p| p.anion() == "CO3") {
            return line("283699", "peroxocarbonate");
        }
        if anions.iter().any(|p| p.charge == 0) {
            return outside("a complex or adduct these rules do not read");
        }
        if cations.contains(&"hydrazine") {
            return line("282510", "salt of hydrazine or hydroxylamine");
        }
        let oxygens: usize = anions
            .iter()
            .filter(|p| p.anion() == "O")
            .map(|p| p.charge.unsigned_abs() as usize + p.hydrogens)
            .sum::<usize>()
            / 2;
        let hydroxide = anions.iter().any(|p| p.anion() == "O" && p.hydrogens > 0);
        // Oxide and hydroxide beside another anion make a basic salt.
        let kinds: BTreeSet<String> = anions
            .iter()
            .map(Part::anion)
            .filter(|a| a != "O")
            .collect();
        let salt = Salt {
            metals: &self.metals,
            cations: &cations,
            ammonium,
            basic: oxygens > 0,
            hydroxide,
            oxygens,
            hydrated,
            aqueous,
            anions: anions.iter().filter(|p| p.anion() != "O").collect(),
        };
        match kinds.len() {
            0 => salt.oxide(),
            1 => salt.read(kinds.first().expect("one kind")),
            _ => outside("several anions"),
        }
    }
}

impl Part {
    /// Halides and halide oxides of one non-metal (heading 28.12).
    fn halide(&self) -> Option<Reading> {
        if self.hydrogens > 0 || self.charge != 0 {
            return None;
        }
        let halogens: Vec<_> = HALOGENS.iter().filter(|h| self.has(h)).collect();
        let centres = self
            .elements
            .keys()
            .filter(|e| !HALOGENS.contains(e) && **e != "O")
            .count();
        if centres != 1 {
            return None;
        }
        match halogens.as_slice() {
            [] => None,
            &[&"Cl"] => Some(line("281219", "chloride of a non-metal")),
            many if !many.contains(&&"Cl") => Some(line("281290", "halide of a non-metal")),
            _ => Some(line("2812", "halide of a non-metal")),
        }
    }
}

struct Salt<'a> {
    metals: &'a BTreeMap<&'static str, usize>,
    /// Kinds of cation, "NH4" for ammonium.
    cations: &'a [&'static str],
    ammonium: usize,
    basic: bool,
    hydroxide: bool,
    oxygens: usize,
    hydrated: bool,
    aqueous: bool,
    anions: Vec<&'a Part>,
}

impl Salt<'_> {
    /// The one cation, or `None` for a double salt.
    fn only(&self) -> Option<&'static str> {
        match self.cations {
            [one] => Some(one),
            _ => None,
        }
    }

    /// Atoms of the alkali metals and ammonium.
    fn univalent(&self) -> usize {
        let alkali = self.metals.iter().filter(|(m, _)| ALKALI.contains(m));
        self.ammonium + alkali.map(|(_, n)| n).sum::<usize>()
    }

    fn hydrogens(&self) -> usize {
        self.anions.iter().map(|p| p.hydrogens).sum()
    }

    fn oxide(&self) -> Reading {
        let Some(metal) = self.only() else {
            return self.oxometallate();
        };
        let atoms = self.metals.get(metal).copied().unwrap_or(0);
        let hydroxide_only = self.hydroxide;
        let code = match metal {
            "NH4" => return line("281420", "ammonia in water"),
            "Na" if hydroxide_only && self.aqueous => "281512",
            "Na" if hydroxide_only => "281511",
            "K" if hydroxide_only => "281520",
            "Mg" if hydroxide_only => "281610",
            "Mg" => return outside("magnesium oxide: see 25.19"),
            "Sr" | "Ba" => "281640",
            "Zn" if !hydroxide_only => "281700",
            "Al" if hydroxide_only => "281830",
            "Al" => "281820",
            "Cr" if !hydroxide_only && self.oxygens == 3 * atoms => "281910",
            "Cr" => "281990",
            "Mn" if !hydroxide_only && self.oxygens == 2 * atoms => "282010",
            "Mn" if !hydroxide_only => "282090",
            "Fe" => "282110",
            "Co" => "282200",
            "Ti" if !hydroxide_only => "282300",
            "Pb" if !hydroxide_only && self.oxygens == atoms => "282410",
            "Pb" if !hydroxide_only => "282490",
            "Li" => "282520",
            "V" => "282530",
            "Ni" => "282540",
            "Cu" => "282550",
            "Ge" if !hydroxide_only => "282560",
            "Zr" if !hydroxide_only => "282560",
            "Mo" => "282570",
            "Sb" if !hydroxide_only => "282580",
            _ => "282590",
        };
        line(
            code,
            if hydroxide_only {
                "metal hydroxide"
            } else {
                "metal oxide"
            },
        )
    }

    /// Salts of oxometallic acids: a base and one metal in its acid.
    fn oxometallate(&self) -> Reading {
        let undecided = || outside("a mixed oxide these rules do not read");
        if self.hydroxide {
            return undecided();
        }
        let acids: Vec<_> = self
            .metals
            .iter()
            .filter(|(m, _)| ["Cr", "Mn", "Mo", "W"].contains(*m) || OXOMETALS.contains(m))
            .collect();
        let bases = self
            .cations
            .iter()
            .filter(|c| **c != "NH4" && !acids.iter().any(|(m, _)| *m == *c));
        if !bases
            .clone()
            .all(|c| ALKALI.contains(c) || ALKALINE_EARTH.contains(c) || matches!(*c, "Mg" | "Pb"))
        {
            return undecided();
        }
        let &[(&metal, &atoms)] = acids.as_slice() else {
            return undecided();
        };
        let positive: usize = self.ammonium
            + self
                .metals
                .iter()
                .filter(|(m, _)| **m != metal)
                .map(|(m, n)| if ALKALI.contains(m) { *n } else { 2 * n })
                .sum::<usize>();
        let Some(charge) = (2 * self.oxygens).checked_sub(positive) else {
            return undecided();
        };
        if charge % atoms != 0 {
            return undecided();
        }
        let base = self.cations.iter().find(|c| **c != metal).copied();
        let one_base = self.cations.len() == 2;
        let code = match (metal, charge / atoms) {
            ("Cr", 6) if one_base && base == Some("Na") && 2 * self.oxygens == 7 * atoms => {
                "284130"
            }
            ("Cr", 6) => "284150",
            ("Mn", 7) if one_base && base == Some("K") => "284161",
            ("Mn", 6 | 7) => "284169",
            ("Mo", 6) => "284170",
            ("W", 6) => "284180",
            (m, _) if OXOMETALS.contains(&m) => "284190",
            _ => return undecided(),
        };
        line(code, "salt of an oxometallic acid")
    }

    fn read(&self, anion: &str) -> Reading {
        let only = self.only();
        let has = |m: &str| self.cations.contains(&m);
        let double = || outside("a double salt these rules do not read");
        match anion {
            "F" if self.basic => outside("a fluoride oxide these rules do not read"),
            "F" => match only {
                Some("Al") => line("282612", "fluoride"),
                Some(_) => line("282619", "fluoride"),
                None if self.metals.len() == 2
                    && self.metals.get("Na")
                        == Some(&(3 * self.metals.get("Al").unwrap_or(&0))) =>
                {
                    line("282630", "sodium hexafluoroaluminate")
                }
                None if ["Al", "Ti", "Zr"].into_iter().any(has) => {
                    line("282690", "complex fluorine salt")
                }
                // Potassium trifluorozincate, for one, was ruled 2842.90.
                None => double(),
            },
            "F6Si" | "BF4" | "F6P" => line("282690", "complex fluorine salt"),
            "Cl" => {
                let Some(metal) = only else { return double() };
                if self.basic {
                    return if metal == "Cu" {
                        line("282741", "chloride oxide or hydroxide")
                    } else {
                        line("282749", "chloride oxide or hydroxide")
                    };
                }
                match metal {
                    "Na" => outside("sodium chloride: see 25.01"),
                    "K" => outside("potassium chloride: see 31.04"),
                    "NH4" => line("282710", "chloride"),
                    "Ca" => line("282720", "chloride"),
                    "Mg" => line("282731", "chloride"),
                    "Al" => line("282732", "chloride"),
                    "Ni" => line("282735", "chloride"),
                    _ => line("282739", "chloride"),
                }
            }
            "Br" => match only {
                Some("Na" | "K") => line("282751", "bromide"),
                Some(_) => line("282759", "bromide"),
                None => double(),
            },
            "I" => match only {
                Some(_) => line("282760", "iodide"),
                None => double(),
            },
            "ClO" | "BrO" | "ClO2" => match only {
                Some("Ca") if anion == "ClO" => line("282810", "hypochlorite"),
                Some(_) => line("282890", "hypochlorite, chlorite or hypobromite"),
                None => double(),
            },
            "ClO3" => match only {
                Some("Na") => line("282911", "chlorate"),
                Some(_) => line("282919", "chlorate"),
                None => double(),
            },
            "ClO4" | "BrO3" | "BrO4" | "IO3" | "IO4" | "IO6" => match only {
                Some(_) => line("282990", "perchlorate, bromate or iodate"),
                None => double(),
            },
            "S" | "S2" | "S3" | "S4" | "S5" | "S6" => match only {
                Some(_) if self.basic => double(),
                Some("Na") => line("283010", "sulphide"),
                Some(_) => line("283090", "sulphide"),
                None => double(),
            },
            "O4S2" => match only {
                Some("Na") => line("283110", "dithionite"),
                Some(_) => line("283190", "dithionite"),
                None => double(),
            },
            "O3S" | "O5S2" => match only {
                Some("Na") => line("283210", "sulphite"),
                Some(_) => line("283220", "sulphite"),
                None => double(),
            },
            "O3S2" => match only {
                Some(_) => line("283230", "thiosulphate"),
                None => double(),
            },
            "O4S" | "O7S2" => self.sulphate(anion),
            "O5S" | "O8S2" if self.anions.iter().all(|p| p.peroxide) => match only {
                Some(_) => line("283340", "peroxosulphate"),
                None => double(),
            },
            "NO2" => match only {
                Some(_) => line("283410", "nitrite"),
                None => double(),
            },
            "NO3" => match only {
                Some("NH4") => outside("ammonium nitrate: see 31.02"),
                Some("Na") => outside("sodium nitrate: see 31.02"),
                Some("K") => line("283421", "nitrate"),
                Some(_) => line("283429", "nitrate"),
                None if has("NH4") && has("Ca") => {
                    outside("double salt of calcium and ammonium nitrate: see 31.02")
                }
                None => double(),
            },
            "O2P" | "O3P" | "O4P" | "O7P2" | "O10P3" | "O9P3" | "O18P6" => self.phosphate(anion),
            "CO3" => self.carbonate(),
            "CN" => match only {
                _ if self.basic => outside("a cyanide oxide these rules do not read"),
                Some("Na") => line("283711", "cyanide"),
                Some("Fe" | "Co") => outside("a complex cyanide these rules do not read"),
                Some(_) => line("283719", "cyanide"),
                None if self
                    .cations
                    .iter()
                    .filter(|c| **c != "NH4" && !ALKALI.contains(c))
                    .count()
                    == 1 =>
                {
                    line("283720", "complex cyanide")
                }
                None => double(),
            },
            "CNS" | "CNO" => match only {
                Some(_) => line("284290", "thiocyanate or cyanate"),
                None => double(),
            },
            "AsO4" | "AsO3" | "O3Se" | "O4Se" | "O3Te" | "O4Te" => match only {
                Some(_) => line("284290", "arsenate, selenate or tellurate"),
                None => double(),
            },
            "N3" if self.anions.iter().all(|p| p.charge == -1) => line("285000", "azide"),
            "N" if !self.basic && self.hydrogens() == 0 => line("285000", "nitride"),
            "P" if !self.basic && self.hydrogens() == 0 => line("285390", "phosphide"),
            "Si" if !self.basic => line("285000", "silicide"),
            "B" if !self.basic => {
                if self.hydrogens() > 0 {
                    line("285000", "hydride")
                } else {
                    line("285000", "boride")
                }
            }
            "C" | "C2" if !self.basic && self.hydrogens() == 0 => match only {
                Some("Ca") => line("284910", "carbide"),
                Some(_) => line("284990", "carbide"),
                None => double(),
            },
            "O2" if self.anions.iter().all(|p| p.charge == -2) => match only {
                Some("Na" | "K") => line("281530", "peroxide"),
                Some("Mg") => line("281610", "peroxide"),
                Some("Sr" | "Ba") => line("281640", "peroxide"),
                Some("Zn") => line("281700", "peroxide"),
                Some(_) => line("282590", "peroxide"),
                None => double(),
            },
            _ => self.silicate_or_borate(),
        }
    }

    fn sulphate(&self, anion: &str) -> Reading {
        let acid = self.hydrogens() > 0 || anion == "O7S2";
        match self.only() {
            Some("NH4") if !acid => outside("ammonium sulphate: see 31.02"),
            Some("K") if !acid => outside("potassium sulphate: see 31.04"),
            Some("Na") if !acid => line("283311", "sulphate"),
            Some("Na") => line("283319", "sulphate"),
            Some("Mg") => line("283321", "sulphate"),
            Some("Al") => line("283322", "sulphate"),
            Some("Ni") => line("283324", "sulphate"),
            Some("Cu") => line("283325", "sulphate"),
            Some("Ba") => line("283327", "sulphate"),
            Some(_) => line("283329", "sulphate"),
            None => {
                let univalent = |c: &&str| matches!(*c, "NH4") || ALKALI.contains(c);
                let trivalent: Vec<_> = self.cations.iter().filter(|c| !univalent(c)).collect();
                match trivalent.as_slice() {
                    // One trivalent metal to two sulphates.
                    &[&m @ ("Al" | "Cr" | "Fe")]
                        if self.cations.len() == 2
                            && !self.basic
                            && self.univalent() == self.metals[m]
                            && 2 * self.metals[m] == self.anions.len() =>
                    {
                        line("283330", "alum")
                    }
                    _ => outside("a double sulphate these rules do not read"),
                }
            }
        }
    }

    fn phosphate(&self, anion: &str) -> Reading {
        let reduced = self
            .anions
            .iter()
            .all(|p| p.hydrogen_on_phosphorus || p.lone_pair_phosphorus);
        let Some(metal) = self.only() else {
            return outside("a double phosphate these rules do not read");
        };
        match anion {
            "O2P" | "O3P" if reduced => line("283510", "phosphinate or phosphonate"),
            "O4P" if self.anions.iter().all(|p| !p.peroxide) => match metal {
                "NH4" if self.hydrogens() > 0 => outside("ammonium phosphate: see 31.05"),
                "Na" if self.hydrogens() > 0 => line("283522", "phosphate"),
                "K" => line("283524", "phosphate"),
                "Ca" if !self.basic && self.anions.iter().all(|p| p.hydrogens == 1) => {
                    line("283525", "phosphate")
                }
                "Ca" => line("283526", "phosphate"),
                _ => line("283529", "phosphate"),
            },
            "O10P3" if metal == "Na" => line("283531", "polyphosphate"),
            "O7P2" | "O10P3" | "O9P3" | "O18P6" | "O3P" => line("283539", "polyphosphate"),
            _ => outside("a phosphorus salt these rules do not read"),
        }
    }

    fn carbonate(&self) -> Reading {
        let Some(metal) = self.only() else {
            return outside("a double carbonate these rules do not read");
        };
        let acid = self.anions.iter().filter(|p| p.hydrogens > 0).count();
        if acid > 0 && acid < self.anions.len() {
            return outside("a carbonate and a hydrogencarbonate together");
        }
        let code = match metal {
            "Na" if acid > 0 => "283630",
            "Na" => "283620",
            "K" => "283640",
            "Li" => "283691",
            "Ca" if acid == 0 && !self.basic => "283650",
            "Ba" if acid == 0 && !self.basic => "283660",
            "Sr" if acid == 0 && !self.basic => "283692",
            _ => "283699",
        };
        line(code, "carbonate")
    }

    fn silicate_or_borate(&self) -> Reading {
        let made_of = |element: &str| {
            self.anions
                .iter()
                .all(|p| p.has(element) && p.elements.keys().all(|e| *e == element || *e == "O"))
        };
        let total = |element: &str| -> usize {
            self.anions
                .iter()
                .filter_map(|p| p.elements.get(element))
                .sum()
        };
        if made_of("Si") {
            return match self.only() {
                Some("Na") if total("O") == 3 * total("Si") && !self.basic => {
                    line("283911", "metasilicate")
                }
                Some("Na") => line("283919", "silicate"),
                Some(_) => line("283990", "silicate"),
                None => line("284210", "double silicate"),
            };
        }
        if made_of("B") {
            if self.anions.iter().any(|p| p.peroxide) {
                return line("284030", "peroxoborate");
            }
            let borax =
                self.only() == Some("Na") && total("B") == 2 * self.metals["Na"] && !self.basic;
            return match (borax, self.hydrated || self.hydrogens() > 0) {
                (true, false) => line("284011", "disodium tetraborate"),
                (true, true) => line("284019", "disodium tetraborate"),
                _ => line("284020", "borate"),
            };
        }
        outside("an anion these rules do not read")
    }
}
