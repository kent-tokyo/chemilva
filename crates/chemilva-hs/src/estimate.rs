use crate::precedent::Rulings;
use crate::preparation::PreparationFunction;
use crate::substances::{Substance, Substances, is_valid_cas};
use crate::{
    Candidate, Code, Composition, Evidence, EvidenceKind, IntendedUse, Level, MatchKind, National,
    Product, State, Status, Subheading, Suggestion, Table,
};
use chemilva_core::Error;

const NOTE_1: &str = "chapter 29 note 1 / chapter 28 note 1";

/// Proposes candidates for one chemically defined substance.
#[derive(Debug, Clone)]
pub struct Estimator {
    table: Table,
    substances: &'static Substances,
    rulings: &'static Rulings,
}

fn note(detail: impl Into<String>) -> Evidence {
    Evidence {
        kind: EvidenceKind::ChapterNote,
        detail: detail.into(),
    }
}

impl Estimator {
    pub fn new(table: Table) -> Result<Self, Error> {
        Ok(Self {
            table,
            substances: Substances::shared()?,
            rulings: Rulings::bundled()?,
        })
    }

    pub fn suggest(&self, product: &Product) -> Result<Suggestion, Error> {
        let mut structure = None;
        let mut result = self.estimate(product, &mut structure)?;
        if product.intended_use == Some(IntendedUse::Fertiliser)
            && result.status != Status::OutOfScope
        {
            ask_about_chapter_31(&mut result);
        }
        result.agreement = crate::agreement::levels(&result, structure.as_deref());
        result.questions = crate::agreement::questions(&result);
        Ok(result)
    }

    fn estimate(
        &self,
        product: &Product,
        structure: &mut Option<String>,
    ) -> Result<Suggestion, Error> {
        if product.direction != self.table.dataset().direction {
            return Err(Error("product and table trade directions differ".into()));
        }
        let cas = product
            .cas
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(cas) = cas.filter(|c| !is_valid_cas(c)) {
            return Err(Error(format!("invalid CAS registry number: {cas}")));
        }
        let name = product
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let smiles = product
            .smiles
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let mut result = Suggestion {
            status: Status::Unknown,
            candidates: Vec::new(),
            missing_information: Vec::new(),
            questions: Vec::new(),
            agreement: Vec::new(),
            notes: Vec::new(),
            precedents: name.map_or_else(Vec::new, |n| self.rulings.about(n)),
            requires_review: true,
            basis: self.table.basis(&product.as_of),
        };
        if !self.table.covers(&product.as_of) {
            result
                .notes
                .push(note("the basis date is outside the table's period"));
            return Ok(result);
        }
        let by_cas = cas.and_then(|c| self.substances.by_cas(c));
        let by_name = name.and_then(|n| self.substances.by_name(n));
        if cas.is_none() && name.is_none() && smiles.is_none() {
            result.status = Status::NeedsInformation;
            result.missing_information = vec!["cas".into(), "name".into(), "smiles".into()];
            return Ok(result);
        }
        if let Some(reason) = self.outside_scope(product, by_cas.or(by_name)) {
            result.status = Status::OutOfScope;
            result.notes.push(note(reason));
            return Ok(result);
        }
        if is_preparation(product.composition.as_ref()) {
            self.preparation(product, &mut result);
            return Ok(result);
        }
        if let Some(missing) = missing_for_composition(product.composition.as_ref()) {
            result.status = Status::NeedsInformation;
            result.missing_information = missing;
            result.notes.push(note(NOTE_1));
            return Ok(result);
        }
        let mut conflict = match (by_cas, by_name, cas, name) {
            (Some(a), Some(b), ..) if a.cas != b.cas => Some(format!(
                "the CAS number and the name are different substances: {} and {}",
                a.cas, b.cas
            )),
            _ => None,
        };
        let aqueous = product.composition == Some(Composition::AqueousSolution);
        let mut candidates = self.named(by_cas, by_name, name, aqueous);
        *structure = self.check_structure(
            smiles,
            aqueous,
            &mut candidates,
            &mut conflict,
            &mut result.notes,
        )?;
        if let Some(detail) = conflict {
            result.status = Status::ConflictingEvidence;
            result.notes.push(Evidence {
                kind: EvidenceKind::Structure,
                detail,
            });
        } else {
            result.status = match candidates.len() {
                0 => Status::Unknown,
                1 => Status::SingleCandidate,
                _ => Status::MultipleCandidates,
            };
        }
        if candidates.is_empty() && smiles.is_none() {
            result.missing_information.push("smiles".into());
        }
        result.candidates = candidates;
        ask_for_subheading(&mut result);
        Ok(result)
    }

    /// Why the goods do not belong to these chapters, if that is already clear.
    fn outside_scope(&self, product: &Product, found: Option<&Substance>) -> Option<String> {
        if let Some(to) = found
            .and_then(|s| s.excluded.as_deref())
            .filter(|_| !is_preparation(product.composition.as_ref()))
        {
            return Some(format!("classified in {to}"));
        }
        let by_use = match product.intended_use {
            Some(IntendedUse::DosedMedicament) => Some("chapter 30 (dosed or retail medicaments)"),
            Some(IntendedUse::Colouring) => Some("chapter 32 (colouring matter and paints)"),
            Some(IntendedUse::Cosmetic) => Some("chapter 33 (perfumery and cosmetics)"),
            Some(IntendedUse::Chemical | IntendedUse::Fertiliser) | None => None,
        };
        if let Some(chapter) = by_use {
            return Some(format!("check {chapter}"));
        }
        if let Some(to) = product
            .preparation_function
            .filter(|_| is_preparation(product.composition.as_ref()))
            .and_then(PreparationFunction::elsewhere)
        {
            return Some(format!("check {to}"));
        }
        None
    }

    /// Mixtures leave chapters 28 and 29; chapter 38 is chosen by function.
    fn preparation(&self, product: &Product, result: &mut Suggestion) {
        result.notes.push(note(format!(
            "not a chemically defined substance, so not chapter 28 or 29 ({NOTE_1})"
        )));
        let Some(function) = product.preparation_function else {
            result.status = Status::NeedsInformation;
            result.missing_information = vec!["preparation_function".into()];
            return;
        };
        let Some(heading) = function.code() else {
            result.status = Status::Unknown;
            result.notes.push(note(
                "38.24 is residual: rule out the headings of other chapters first",
            ));
            return;
        };
        let evidence = Evidence {
            kind: EvidenceKind::ChapterNote,
            detail: format!("stated function: {function:?}; {}", function.caution()),
        };
        result.candidates.extend(
            heading
                .parse()
                .ok()
                .and_then(|c| self.candidate(&c, evidence)),
        );
        if !result.candidates.is_empty()
            && let Some(other) = function.residual_alternative()
        {
            let evidence = Evidence {
                kind: EvidenceKind::ChapterNote,
                detail: format!(
                    "{heading} takes the prepared product only; a raw material or another form may be {other}"
                ),
            };
            result.candidates.extend(
                other
                    .parse()
                    .ok()
                    .and_then(|c| self.candidate(&c, evidence)),
            );
        }
        result.status = match result.candidates.len() {
            0 => Status::Unknown,
            1 => Status::SingleCandidate,
            _ => Status::MultipleCandidates,
        };
        ask_for_subheading(result);
    }

    /// Candidates from the substance list and from tariff descriptions.
    fn named(
        &self,
        by_cas: Option<&Substance>,
        by_name: Option<&Substance>,
        name: Option<&str>,
        aqueous: bool,
    ) -> Vec<Candidate> {
        let listed = |s: &Substance| {
            let code = s.aqueous_code.as_ref().filter(|_| aqueous);
            code.or(s.code.as_ref()).cloned()
        };
        // A dry-form line that shares the name must not reappear from the
        // description search below.
        let replaced: Vec<String> = [by_cas, by_name]
            .into_iter()
            .flatten()
            .filter(|s| aqueous && s.aqueous_code.is_some())
            .filter_map(|s| s.code.clone())
            .collect();
        let mut candidates: Vec<Candidate> = Vec::new();
        let mut add = |code: &str, kind: EvidenceKind, detail: String| {
            let Ok(code) = code.parse::<Code>() else {
                return;
            };
            if let Some(c) = candidates.iter_mut().find(|c| c.code == code) {
                if c.evidence.iter().any(|e| e.kind == kind) {
                    return;
                }
                c.evidence.push(Evidence { kind, detail });
            } else if let Some(c) = self.candidate(&code, Evidence { kind, detail }) {
                candidates.push(c);
            }
        };
        if let Some((s, code)) = by_cas.and_then(|s| Some((s, listed(s)?))) {
            add(
                &code,
                EvidenceKind::CasNumber,
                format!("CAS {} is listed for this line", s.cas),
            );
        }
        if let Some((s, code)) = by_name.and_then(|s| Some((s, listed(s)?))) {
            add(
                &code,
                EvidenceKind::SubstanceName,
                format!("name of CAS {}", s.cas),
            );
        }
        for query in name.into_iter().flat_map(isomer_forms) {
            let day = &self.table.dataset().effective_from;
            let Ok(found) = self.table.search(query, day, usize::MAX) else {
                continue;
            };
            for m in found.matches {
                let dry = replaced.iter().any(|c| c == m.entry.node.code.as_str());
                if m.kind == MatchKind::Exact && m.entry.level == Level::Subheading && !dry {
                    add(
                        m.entry.node.code.as_str(),
                        EvidenceKind::TariffDescription,
                        format!("the line reads {}", m.entry.node.name),
                    );
                }
            }
        }
        candidates
    }

    fn candidate(&self, code: &Code, evidence: Evidence) -> Option<Candidate> {
        let entry = self
            .table
            .lookup(code, &self.table.dataset().effective_from);
        let found = (entry.state == State::Found).then_some(entry.entry?)?;
        let mut node = found.node;
        let mut evidence = vec![evidence];
        let mut subheadings = Vec::new();
        if node.code.level() == Level::Heading {
            // A heading with one subheading leaves nothing to choose.
            if let [only] = entry.children.as_slice() {
                evidence.push(note(format!("{} has no other subheading", node.code)));
                node = only.node.clone();
            } else {
                subheadings = entry
                    .children
                    .into_iter()
                    .map(|c| Subheading {
                        code: c.node.code,
                        name: c.node.name,
                        name_en: c.node.name_en,
                    })
                    .collect();
            }
        }
        let national = self
            .table
            .statistical(&node.code)
            .map(|n| National {
                code: n.code.clone(),
                name: n.name.clone(),
                groups: n.groups.clone(),
            })
            .collect();
        Some(Candidate {
            national: if node.code.level() == Level::Heading {
                Vec::new()
            } else {
                national
            },
            code: node.code.clone(),
            level: node.code.level(),
            name: node.name,
            name_en: node.name_en,
            subheadings,
            evidence,
        })
    }

    /// A SMILES either supports the named candidates, contradicts them or, when
    /// nothing is named, proposes a heading.
    #[cfg(feature = "structure")]
    fn check_structure(
        &self,
        smiles: Option<&str>,
        aqueous: bool,
        candidates: &mut Vec<Candidate>,
        conflict: &mut Option<String>,
        notes: &mut Vec<Evidence>,
    ) -> Result<Option<String>, Error> {
        let Some(smiles) = smiles else {
            return Ok(None);
        };
        let reading = crate::structure::read(smiles, aqueous)?;
        let Some(code) = reading.code else {
            notes.push(Evidence {
                kind: EvidenceKind::Structure,
                detail: format!(
                    "no heading from the structure: {}",
                    reading.reason.unwrap_or("unknown")
                ),
            });
            return Ok(None);
        };
        // Note 3 decides the heading; a subheading only refines it.
        let heading = &code[..4];
        let detail = if heading.starts_with("28") {
            format!(
                "{}: code {code}, read from the formula",
                reading.groups.join(", ")
            )
        } else if reading.groups.is_empty() {
            format!("hydrocarbon: code {code}")
        } else {
            format!("{}: code {code}", reading.groups.join(", "))
        };
        let evidence = Evidence {
            kind: EvidenceKind::Structure,
            detail,
        };
        if candidates.is_empty() {
            candidates.extend(code.parse().ok().and_then(|c| self.candidate(&c, evidence)));
            return Ok(Some(code.to_string()));
        }
        for c in candidates.iter_mut() {
            // A chapter 28 line may be named without a rule that reads it.
            if c.code.chapter() != "29" && !heading.starts_with("28") {
                continue;
            }
            if c.code.as_str().starts_with(heading) {
                c.evidence.push(evidence.clone());
            } else {
                *conflict = Some(format!(
                    "{}, but the named line is {}",
                    evidence.detail, c.code
                ));
            }
        }
        Ok(Some(code.to_string()))
    }

    #[cfg(not(feature = "structure"))]
    fn check_structure(
        &self,
        smiles: Option<&str>,
        _: bool,
        _: &mut Vec<Candidate>,
        _: &mut Option<String>,
        notes: &mut Vec<Evidence>,
    ) -> Result<Option<String>, Error> {
        if smiles.is_some() {
            notes.push(Evidence {
                kind: EvidenceKind::Structure,
                detail: "the SMILES was not read: build with the structure feature".into(),
            });
        }
        Ok(None)
    }
}

/// Chapter 31 takes only the goods its notes list, so a stated use as a
/// fertiliser does not settle the chapter either way.
fn ask_about_chapter_31(result: &mut Suggestion) {
    result.notes.push(note(
        "check chapter 31 first: 31.02 to 31.05 take only the goods their notes list; \
         other fertilisers stay where their composition puts them",
    ));
    result
        .missing_information
        .push("chapter_31_listed_goods".into());
    if result.status == Status::SingleCandidate {
        result.status = Status::NeedsInformation;
    }
}

fn ask_for_subheading(result: &mut Suggestion) {
    if result.candidates.iter().any(|c| !c.subheadings.is_empty()) {
        result.missing_information.push("subheading".into());
    }
}

/// The name, and the name without a leading optical-isomer mark: the tariff
/// lines name the substance, not one of its enantiomers.
fn isomer_forms(name: &str) -> impl Iterator<Item = &str> {
    let bare = ["DL-", "D-", "L-", "dl-", "(±)-"]
        .iter()
        .find_map(|mark| name.strip_prefix(mark));
    std::iter::once(name).chain(bare)
}

/// A preparation, or a solution whose solvent goes beyond safety or transport.
fn is_preparation(composition: Option<&Composition>) -> bool {
    matches!(
        composition,
        Some(
            Composition::Preparation
                | Composition::SolutionInSolvent {
                    for_safety_or_transport_only: Some(false),
                    ..
                }
                | Composition::SolutionInSolvent {
                    suited_to_specific_use: Some(true),
                    ..
                }
        )
    )
}

fn missing_for_composition(composition: Option<&Composition>) -> Option<Vec<String>> {
    match composition {
        None => Some(vec!["composition".into()]),
        Some(Composition::SolutionInSolvent {
            for_safety_or_transport_only,
            suited_to_specific_use,
        }) if for_safety_or_transport_only.is_none() || suited_to_specific_use.is_none() => {
            let mut missing = Vec::new();
            if for_safety_or_transport_only.is_none() {
                missing.push("composition.for_safety_or_transport_only".into());
            }
            if suited_to_specific_use.is_none() {
                missing.push("composition.suited_to_specific_use".into());
            }
            Some(missing)
        }
        _ => None,
    }
}
