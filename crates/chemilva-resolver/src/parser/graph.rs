//! Molecular graph types.

/// Chemical element supported by this library.
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    /// Carbon
    C,
    /// Hydrogen
    H,
    /// Oxygen
    O,
    /// Nitrogen
    N,
    /// Sulfur
    S,
    /// Phosphorus
    P,
    /// Fluorine
    F,
    /// Chlorine
    Cl,
    /// Bromine
    Br,
    /// Iodine
    I,
}

impl Element {
    pub fn symbol(&self) -> &'static str {
        match self {
            Element::C => "C",
            Element::H => "H",
            Element::O => "O",
            Element::N => "N",
            Element::S => "S",
            Element::P => "P",
            Element::F => "F",
            Element::Cl => "Cl",
            Element::Br => "Br",
            Element::I => "I",
        }
    }

    pub fn valence(&self) -> u8 {
        match self {
            Element::C => 4,
            Element::N => 3,
            Element::O | Element::S => 2,
            Element::P => 3,
            Element::F | Element::Cl | Element::Br | Element::I | Element::H => 1,
        }
    }
}

/// Chemical bond order.
#[derive(Debug, Clone, PartialEq)]
pub enum BondOrder {
    /// Single bond (degree 1)
    Single,
    /// Double bond (degree 2)
    Double,
    /// Triple bond (degree 3)
    Triple,
}

impl BondOrder {
    pub fn degree(&self) -> u8 {
        match self {
            BondOrder::Single => 1,
            BondOrder::Double => 2,
            BondOrder::Triple => 3,
        }
    }
}

/// An atom in the molecular graph.
#[derive(Debug, Clone)]
pub struct Atom {
    /// Element type.
    pub element: Element,
    /// Formal charge (0 for uncharged atoms).
    pub charge: i8,
    /// Number of implicit (unlisted) hydrogen atoms on this atom.
    pub implicit_h: u8,
}

/// A directed bond from one atom to another.
///
/// Bonds are stored symmetrically — both `bonds[a]` and `bonds[b]` contain entries
/// for any bond between atoms `a` and `b`.
#[derive(Debug, Clone)]
pub struct Bond {
    /// Index of the atom at the other end of this bond.
    pub to: usize,
    /// Bond order (Single, Double, or Triple).
    pub order: BondOrder,
}

/// Molecular graph: atoms with adjacency lists.
#[derive(Debug, Clone, Default)]
pub struct MolGraph {
    pub atoms: Vec<Atom>,
    pub bonds: Vec<Vec<Bond>>,
}

impl MolGraph {
    /// Add a new atom bonded to `parent` and return its index.
    pub(super) fn attach(&mut self, parent: usize, element: Element, order: BondOrder) -> usize {
        let idx = self.add_atom(element);
        self.add_bond(parent, idx, order);
        idx
    }

    pub(super) fn add_atom(&mut self, element: Element) -> usize {
        let idx = self.atoms.len();
        self.atoms.push(Atom {
            element,
            charge: 0,
            implicit_h: 0,
        });
        self.bonds.push(Vec::new());
        idx
    }

    pub(super) fn add_bond(&mut self, a: usize, b: usize, order: BondOrder) {
        self.bonds[a].push(Bond {
            to: b,
            order: order.clone(),
        });
        self.bonds[b].push(Bond { to: a, order });
    }

    pub(super) fn fill_implicit_h(&mut self) {
        for i in 0..self.atoms.len() {
            self.atoms[i].implicit_h = self.normal_h(i);
        }
    }

    /// Hydrogens that fill the normal valence of atom `idx`.
    fn normal_h(&self, idx: usize) -> u8 {
        // Saturating: a name can repeat a locant hundreds of times.
        let used = self.bonds[idx]
            .iter()
            .fold(0u8, |sum, b| sum.saturating_add(b.order.degree()));
        self.atoms[idx].element.valence().saturating_sub(used)
    }

    /// Whether atom `idx` is uncharged and has the hydrogens its valence calls for.
    pub(super) fn is_normal(&self, idx: usize) -> bool {
        let atom = &self.atoms[idx];
        atom.charge == 0 && atom.implicit_h == self.normal_h(idx)
    }
}
