//! # chemilva-resolver
//!
//! Library for resolving chemical names → SMILES, IUPAC names, InChI identifiers,
//! and molecular properties. Supports CJK (Japanese Katakana, Chinese Hanzi) synonyms,
//! trivial names, and systematic IUPAC nomenclature. WASM-compatible.
//!
//! ## Quick start
//!
//! ```rust
//! use chemilva_resolver::resolve;
//!
//! let r = resolve("ethanol").unwrap();
//! assert_eq!(r.smiles, "CCO");
//! assert_eq!(r.canonical_name, "ethanol");
//! assert!(r.confidence >= 0.9);
//! ```
//!
//! ## Resolution pipeline
//!
//! 1. **Normalize** — CJK full-width, katakana prolonged mark, Greek letters, whitespace
//! 2. **Dictionary lookup** — Perfect-hash map of ~200 common synonyms (incl. CJK)
//! 3. **IUPAC parser** — Recursive-descent parser for systematic names (C1-C20, basic func. groups)
//!
//! ## Features
//!
//! - `inchi` — standard InChI and InChIKey. Off by default: it compiles the IUPAC
//!   InChI C library, so it needs a C compiler (clang for `wasm32-unknown-unknown`).
//!   Without it the crate is pure Rust.

pub mod dict;
mod error;
#[cfg(feature = "inchi")]
mod inchi;
pub mod normalizer;
pub mod parser;

#[cfg(feature = "wasm")]
mod wasm;

#[cfg(feature = "python")]
mod py;

pub use error::ResolveError;
pub use parser::MolGraph;

use std::borrow::Cow;

/// Source that produced a [`ResolveResult`].
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum ResolveSource {
    /// Name was found in the built-in synonym dictionary.
    Dictionary,
    /// Name was parsed by the IUPAC systematic-name parser.
    Parser,
}

/// The result of resolving a chemical name.
///
/// The formula and weight require a molecular graph and are `None` when the name was
/// resolved via a `DirectSmiles` dictionary entry, because no graph is built in
/// that path.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ResolveResult {
    /// Canonical SMILES string.
    pub smiles: String,
    /// Normalized or dictionary-canonical name.
    pub canonical_name: String,
    /// Which resolution step produced this result.
    pub source: ResolveSource,
    /// Molecular formula in Hill notation (e.g. `"C2H6O"`).
    /// `None` for DirectSmiles dictionary entries.
    pub molecular_formula: Option<String>,
    /// Molecular weight in g/mol (IUPAC 2021 standard atomic weights).
    /// `None` for DirectSmiles dictionary entries.
    pub molecular_weight: Option<f64>,
    /// Confidence score in `0.0..=1.0`.
    ///
    /// | Scenario | Score |
    /// |----------|-------|
    /// | Exact dict match, DirectSmiles | 1.00 |
    /// | Exact dict match, CanonicalName | 0.95 |
    /// | Dict match after normalization  | 0.90 |
    /// | IUPAC parser                   | 0.85 |
    pub confidence: f64,
    /// Standard InChI (e.g. `"InChI=1S/C2H6O/c1-2-3/h3H,2H2,1H3"`).
    /// `None` without the `inchi` feature, or when it cannot be generated.
    pub inchi: Option<String>,
    /// Standard InChIKey (e.g. `"LFQSCWFLJHTTHZ-UHFFFAOYSA-N"`).
    /// `None` whenever `inchi` is.
    pub inchi_key: Option<String>,
}

// ── Public API ────────────────────────────────────────────────────────────────

/// Resolve any chemical name to SMILES and associated identifiers.
///
/// Pipeline: normalize → dictionary lookup → IUPAC parser.
///
/// # Errors
///
/// Returns [`ResolveError::NotFound`] if the name is not in the dictionary and
/// cannot be parsed as a systematic IUPAC name. Returns [`ResolveError::ParseError`]
/// on structural parse failures.
///
/// # Examples
///
/// ```rust
/// use chemilva_resolver::resolve;
///
/// let r = resolve("propan-2-one").unwrap();
/// assert_eq!(r.smiles, "CC(=O)C");
/// assert_eq!(r.molecular_formula.as_deref(), Some("C3H6O"));
/// assert!(r.confidence >= 0.85);
/// ```
pub fn resolve(name: &str) -> Result<ResolveResult, ResolveError> {
    let normalized = normalizer::normalize_lowercase(name);
    // Was non-trivial normalization needed?
    // Non-ASCII input (CJK, Greek) or structural normalization (fullwidth, prolonged mark).
    let was_normalized = !name.is_ascii() || name.to_ascii_lowercase() != normalized;

    if let Some(mut entry) = dict::lookup_synonym(&normalized) {
        let mut canonical_name = normalized.clone();
        // Some katakana names map to an English name that is itself a SMILES
        // entry (e.g. benzene), which the parser cannot read.
        if let dict::DictEntry::CanonicalName(canonical) = entry {
            if let Some(direct @ dict::DictEntry::DirectSmiles(_)) = dict::lookup_synonym(canonical)
            {
                canonical_name = canonical.to_string();
                entry = direct;
            }
        }
        return match entry {
            dict::DictEntry::CanonicalName(canonical) => from_graph(
                &parser::parse_iupac(canonical)?,
                canonical.to_string(),
                ResolveSource::Dictionary,
                if was_normalized { 0.90 } else { 0.95 },
            ),
            dict::DictEntry::DirectSmiles(smiles) => {
                let (inchi, inchi_key) = inchi_pair(smiles);
                Ok(ResolveResult {
                    smiles: smiles.to_string(),
                    canonical_name,
                    source: ResolveSource::Dictionary,
                    molecular_formula: None,
                    molecular_weight: None,
                    confidence: if was_normalized { 0.90 } else { 1.00 },
                    inchi,
                    inchi_key,
                })
            }
        };
    }

    let graph = parser::parse_iupac(&normalized)?;
    from_graph(&graph, normalized, ResolveSource::Parser, 0.85)
}

/// A result with every field derived from the molecular graph.
fn from_graph(
    graph: &MolGraph,
    canonical_name: String,
    source: ResolveSource,
    confidence: f64,
) -> Result<ResolveResult, ResolveError> {
    let smiles = parser::smiles::to_smiles(graph);
    let (inchi, inchi_key) = inchi_pair(&smiles);
    Ok(ResolveResult {
        smiles,
        canonical_name,
        source,
        molecular_formula: Some(parser::formula::molecular_formula(graph)),
        molecular_weight: Some(parser::formula::molecular_weight(graph)),
        confidence,
        inchi,
        inchi_key,
    })
}

/// InChI and InChIKey of a resolved structure, both `None` when unavailable.
#[cfg(feature = "inchi")]
fn inchi_pair(smiles: &str) -> (Option<String>, Option<String>) {
    inchi::from_smiles(smiles).ok().unzip()
}

#[cfg(not(feature = "inchi"))]
fn inchi_pair(_smiles: &str) -> (Option<String>, Option<String>) {
    (None, None)
}

/// Resolve a batch of chemical names, returning one result per input in order.
///
/// Each entry is independently resolved; errors in one name do not affect others.
///
/// # Examples
///
/// ```rust
/// use chemilva_resolver::resolve_batch;
///
/// let results = resolve_batch(&["methane", "ethanol", "water"]);
/// assert_eq!(results.len(), 3);
/// assert_eq!(results[0].as_ref().unwrap().smiles, "C");
/// ```
pub fn resolve_batch(names: &[&str]) -> Vec<Result<ResolveResult, ResolveError>> {
    names.iter().map(|&n| resolve(n)).collect()
}

/// Normalize a chemical name (CJK-safe, zero-copy when already normalized).
///
/// Applies full-width → half-width, katakana prolonged mark → hyphen,
/// Greek letter → ASCII, and whitespace collapse/trim.
///
/// # Examples
///
/// ```rust
/// use chemilva_resolver::normalize;
///
/// assert_eq!(normalize("α-D-glucose"), "alpha-D-glucose");
/// assert_eq!(normalize("ethanol"), "ethanol"); // zero-copy
/// ```
pub fn normalize(name: &str) -> Cow<'_, str> {
    normalizer::normalize(name)
}

/// Dictionary-only lookup (no IUPAC parsing).
///
/// Returns `None` if the name (after lowercase) is not in any dictionary.
/// Use [`resolve`] for full resolution including systematic names.
///
/// # Examples
///
/// ```rust
/// use chemilva_resolver::lookup;
///
/// assert!(lookup("benzene").is_some());
/// assert!(lookup("xyzzy").is_none());
/// ```
pub fn lookup(name: &str) -> Option<dict::DictEntry<'static>> {
    dict::lookup_synonym(name)
}

/// Parse a SMILES string into an IUPAC systematic name (straight-chain acyclic only).
///
/// Supports the same functional groups as the IUPAC parser:
/// alkanes, alkenes, alkynes, alcohols, ketones, aldehydes, carboxylic acids,
/// amines, thiols, nitriles, and amides.
///
/// # Errors
///
/// Returns [`ResolveError::ParseError`] for:
/// - Branched or cyclic molecules
/// - Aromatic atoms (lowercase SMILES)
/// - Unsupported elements
///
/// # Examples
///
/// ```rust
/// use chemilva_resolver::smiles_to_iupac;
///
/// assert_eq!(smiles_to_iupac("CCCCO").unwrap(), "butan-1-ol");
/// assert_eq!(smiles_to_iupac("CCCC").unwrap(), "butane");
/// assert!(smiles_to_iupac("CC(C)CC").is_err()); // branched → error
/// ```
pub fn smiles_to_iupac(smiles: &str) -> Result<String, ResolveError> {
    let graph = parser::smiles_parser::parse_smiles(smiles)?;
    parser::iupac_namer::mol_to_iupac(&graph)
}

/// Generate the standard InChI of a SMILES string.
///
/// Unlike [`smiles_to_iupac`], this accepts rings, aromatic atoms, charges and
/// stereochemistry.
///
/// # Errors
///
/// Returns [`ResolveError::ParseError`] if the SMILES cannot be parsed or the
/// InChI library rejects the structure.
///
/// # Examples
///
/// ```rust
/// use chemilva_resolver::smiles_to_inchi;
///
/// assert_eq!(smiles_to_inchi("CCO").unwrap(), "InChI=1S/C2H6O/c1-2-3/h3H,2H2,1H3");
/// ```
#[cfg(feature = "inchi")]
pub fn smiles_to_inchi(smiles: &str) -> Result<String, ResolveError> {
    Ok(inchi::from_smiles(smiles)?.0)
}

/// Generate the standard InChIKey of a SMILES string.
///
/// # Errors
///
/// Same as [`smiles_to_inchi`].
///
/// # Examples
///
/// ```rust
/// use chemilva_resolver::smiles_to_inchikey;
///
/// assert_eq!(smiles_to_inchikey("CCO").unwrap(), "LFQSCWFLJHTTHZ-UHFFFAOYSA-N");
/// ```
#[cfg(feature = "inchi")]
pub fn smiles_to_inchikey(smiles: &str) -> Result<String, ResolveError> {
    Ok(inchi::from_smiles(smiles)?.1)
}
