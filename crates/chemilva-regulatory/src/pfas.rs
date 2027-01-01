//! Which published structural definitions of PFAS a structure meets.
//!
//! A definition describes molecules. Meeting one does not say that a substance
//! is regulated, and not meeting one does not say that it is unregulated: laws
//! add concentration limits, exemptions and lists of their own. Use the list
//! screening of this crate for the lists.
use chematic_smarts::{MatchConfig, find_match_atom_sets_perceived, parse_smarts};
use chemilva_core::Error;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PfasOutcome {
    Matched,
    NotMatched,
    /// No structure, an unreadable one, or one with an unspecified part.
    Undetermined,
}

#[derive(Debug, Clone, Serialize)]
pub struct PfasRule {
    /// The structural unit as the definition writes it.
    pub unit: &'static str,
    /// Atom indices of each match, numbered as the atoms appear in the SMILES.
    pub atoms: Vec<Vec<usize>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PfasDefinition {
    pub id: &'static str,
    pub title: &'static str,
    pub outcome: PfasOutcome,
    pub matched: Vec<PfasRule>,
    pub source: &'static str,
    pub source_url: &'static str,
    /// Day the wording was read.
    pub verified_on: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct PfasReport {
    pub smiles: Option<String>,
    /// Why every definition is undetermined.
    pub reason: Option<String>,
    pub definitions: Vec<PfasDefinition>,
    pub notice: &'static str,
}

struct Definition {
    id: &'static str,
    title: &'static str,
    /// (unit as written, SMARTS).
    units: &'static [(&'static str, &'static str)],
    source: &'static str,
    source_url: &'static str,
    verified_on: &'static str,
}

const DEFINITIONS: &[Definition] = &[
    Definition {
        id: "oecd_2021",
        title: "OECD 2021",
        units: &[(
            "a fully fluorinated methyl or methylene carbon atom, without any H, Cl, Br or I atom attached to it",
            "[CX4;H0;!$(C~[Cl,Br,I])](F)F",
        )],
        source: "OECD, Reconciling Terminology of the Universe of PFAS, ENV/CBC/MONO(2021)25, as quoted in PMC10827356",
        source_url: "https://pmc.ncbi.nlm.nih.gov/articles/PMC10827356/",
        verified_on: "2027-01-01",
    },
    Definition {
        id: "us_tsca_8a7",
        title: "United States, TSCA section 8(a)(7) reporting rule (40 CFR 705.3)",
        units: &[
            (
                "R-(CF2)-CF(R')R'', both carbons saturated",
                "[CX4](F)(F)[CX4]F",
            ),
            (
                "R-CF2OCF2-R', R and R' being F, O or saturated carbon",
                "[CX4](F)(F)([F,O,$([CX4])])O[CX4](F)(F)[F,O,$([CX4])]",
            ),
            (
                "CF3C(CF3)R'R'', R' and R'' being F or saturated carbon",
                "[CX4](F)(F)(F)[CX4]([CX4](F)(F)F)([F,$([CX4])])[F,$([CX4])]",
            ),
        ],
        source: "40 CFR 705.3",
        source_url: "https://www.law.cornell.edu/cfr/text/40/705.3",
        verified_on: "2027-01-01",
    },
];

const NOTICE: &str = "A match with a structural definition, not a statement that the substance \
                      is or is not regulated.";

/// Compare the structure given as SMILES with each definition.
pub fn pfas_screen(smiles: Option<&str>) -> Result<PfasReport, Error> {
    let smiles = smiles.map(str::trim).filter(|s| !s.is_empty());
    let parsed = match smiles {
        None => Err("no structure".to_string()),
        Some(s) if s.contains('*') => {
            Err("the structure has an unspecified part (*), as for a polymer".into())
        }
        Some(s) => chematic_smiles::parse(s).map_err(|e| format!("unreadable SMILES: {e:?}")),
    };
    let mut definitions = Vec::new();
    for d in DEFINITIONS {
        let mut matched = Vec::new();
        if let Ok(molecule) = &parsed {
            for &(unit, smarts) in d.units {
                let query = parse_smarts(smarts).map_err(|e| Error(format!("{smarts}: {e:?}")))?;
                // The same atoms reached by another order are one match.
                let atoms: BTreeSet<Vec<usize>> =
                    find_match_atom_sets_perceived(&query, molecule, &MatchConfig::default())
                        .into_iter()
                        .map(|set| {
                            let mut atoms: Vec<usize> = set.into_iter().map(Into::into).collect();
                            atoms.sort_unstable();
                            atoms
                        })
                        .collect();
                if !atoms.is_empty() {
                    matched.push(PfasRule {
                        unit,
                        atoms: atoms.into_iter().collect(),
                    });
                }
            }
        }
        definitions.push(PfasDefinition {
            id: d.id,
            title: d.title,
            outcome: match (&parsed, matched.is_empty()) {
                (Err(_), _) => PfasOutcome::Undetermined,
                (Ok(_), false) => PfasOutcome::Matched,
                (Ok(_), true) => PfasOutcome::NotMatched,
            },
            matched,
            source: d.source,
            source_url: d.source_url,
            verified_on: d.verified_on,
        });
    }
    Ok(PfasReport {
        smiles: smiles.map(Into::into),
        reason: parsed.err(),
        definitions,
        notice: NOTICE,
    })
}

/// [`pfas_screen`] as JSON.
pub fn pfas_screen_json(smiles: &str) -> Result<String, Error> {
    serde_json::to_string(&pfas_screen(Some(smiles))?).map_err(|e| Error(e.to_string()))
}
