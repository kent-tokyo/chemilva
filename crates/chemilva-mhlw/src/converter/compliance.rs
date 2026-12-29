//! Country-specific SDS compliance gap analysis.
//!
//! [`generate_compliance_diff`] inspects a converted [`SdsRoot`] and checks it
//! against the mandatory requirements of a specific national SDS standard,
//! returning a [`ComplianceDiffReport`] that lists every gap with severity and
//! a human-readable recommendation.
//!
//! The report is included in [`super::ConversionReport::compliance_diff`] and is
//! also written as a companion `<stem>_compliance_<country>.json` file by the CLI.

use serde::{Deserialize, Serialize};

use crate::country::SourceCountry;
use crate::schema::SdsRoot;

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

/// One identified gap between the converted SDS and a national regulatory requirement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceGap {
    /// SDS section number (1–16).
    pub section: u8,
    /// Dot-path to the affected field in the MHLW JSON schema.
    pub field: String,
    /// Regulatory severity: `"Critical"`, `"Major"`, or `"Advisory"`.
    pub severity: String,
    /// Human-readable description of what the standard requires.
    pub requirement: String,
    /// Actionable suggestion for how to fill the gap.
    pub recommendation: String,
}

/// Full compliance-gap report for a single target country.
///
/// Serialised as JSON alongside the main SDS JSON output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceDiffReport {
    /// English name of the target country (e.g. `"China"`).
    pub target_country: String,
    /// Primary regulatory standard (e.g. `"GB/T 16483-2008 / GB/T 17519-2013"`).
    pub standard: String,
    /// Number of gaps found (0 = fully compliant with checked rules).
    pub gap_count: usize,
    /// Ordered list of compliance gaps; empty if no gaps detected.
    pub gaps: Vec<ComplianceGap>,
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Generate a compliance-gap report for `sds` against `country`'s regulatory standard.
pub fn generate_compliance_diff(sds: &SdsRoot, country: SourceCountry) -> ComplianceDiffReport {
    let mut gaps: Vec<ComplianceGap> = Vec::new();

    match country {
        SourceCountry::China => check_china(sds, &mut gaps),
        SourceCountry::Korea => check_korea(sds, &mut gaps),
        SourceCountry::Taiwan => check_taiwan(sds, &mut gaps),
        SourceCountry::Japan => check_japan(sds, &mut gaps),
        SourceCountry::Eu => check_eu(sds, &mut gaps),
        SourceCountry::UnitedStates => check_us(sds, &mut gaps),
    }

    let gap_count = gaps.len();
    ComplianceDiffReport {
        target_country: country.name_en().into(),
        standard: country.regulatory_standard().into(),
        gap_count,
        gaps,
    }
}

// ---------------------------------------------------------------------------
// Country-specific rule sets
// ---------------------------------------------------------------------------

fn check_china(sds: &SdsRoot, gaps: &mut Vec<ComplianceGap>) {
    // ── Section 1: 24-hour emergency contact ────────────────────────────────
    if !has_emergency_contact(sds) {
        gaps.push(ComplianceGap {
            section: 1,
            field: "Identification.SupplierInformation.EmergencyContact".into(),
            severity: "Critical".into(),
            requirement: "GB/T 16483 §5.1 mandates a 24-hour emergency telephone number \
                          (紧急电话 / 24小时应急电话) on every SDS."
                .into(),
            recommendation: "Add an EmergencyContact entry with Phone set to the 24-hour \
                             emergency line and WorkingHours set to '24小时'."
                .into(),
        });
    }

    // ── Section 8: Chinese occupational exposure limits ─────────────────────
    if !has_exposure_limit_reference(sds, &["GBZ", "职业接触限值", "职业卫生"]) {
        gaps.push(ComplianceGap {
            section: 8,
            field: "ExposureControlPersonalProtection".into(),
            severity: "Major".into(),
            requirement: "GB/T 17519 §8 requires Chinese occupational exposure limits \
                          (职业接触限值) referencing GBZ 2 where values exist."
                .into(),
            recommendation: "Add OEL values from GBZ 2 (Chinese OSHA standard) into \
                             ExposureControlPersonalProtection.OccupationalExposureLimits."
                .into(),
        });
    }

    // ── Section 11: Category 5 acute toxicity ───────────────────────────────
    if !has_acute_toxicity_data(sds) {
        gaps.push(ComplianceGap {
            section: 11,
            field: "ToxicologicalInformation[].AcuteToxicity".into(),
            severity: "Major".into(),
            requirement: "GB/T 16483 requires acute toxicity data (LD50/LC50) for all \
                          relevant exposure routes, including GHS Category 5 \
                          (oral LD50 2000–5000 mg/kg) where applicable."
                .into(),
            recommendation: "Extract and populate AcuteToxicity.ExposureRoute entries for \
                             oral, dermal, and inhalation routes with LD50/LC50 values."
                .into(),
        });
    }

    // ── Section 15: Chinese regulatory references ────────────────────────────
    if !regulatory_mentions_keyword(sds, &["危险化学品", "GB 13690", "GB13690", "GB 30000"]) {
        gaps.push(ComplianceGap {
            section: 15,
            field: "RegulatoryInformation.OtherLegislation".into(),
            severity: "Critical".into(),
            requirement: "GB/T 16483 §15 requires explicit reference to the Hazardous \
                          Chemicals Catalogue (危险化学品目录) and GB 13690 classification."
                .into(),
            recommendation: "Add entries in RegulatoryInformation.OtherLegislation \
                             referencing 危险化学品目录 and GB 13690/GB 30000 series."
                .into(),
        });
    }
}

fn check_korea(sds: &SdsRoot, gaps: &mut Vec<ComplianceGap>) {
    // ── Section 1: emergency contact ────────────────────────────────────────
    if !has_emergency_contact(sds) {
        gaps.push(ComplianceGap {
            section: 1,
            field: "Identification.SupplierInformation.EmergencyContact".into(),
            severity: "Critical".into(),
            requirement: "K-GHS (산업안전보건법 별표 18) requires an emergency contact \
                          phone number (국가 응급 대응: 1588-9119 or equivalent)."
                .into(),
            recommendation: "Add EmergencyContact with Phone set to the Korean emergency \
                             response line (1588-9119) or supplier emergency number."
                .into(),
        });
    }

    // ── Section 15: K-REACH / KOSHA reference ───────────────────────────────
    if !regulatory_mentions_keyword(
        sds,
        &["K-REACH", "화학물질관리법", "산업안전보건법", "KOSHA"],
    ) {
        gaps.push(ComplianceGap {
            section: 15,
            field: "RegulatoryInformation.OtherLegislation".into(),
            severity: "Major".into(),
            requirement: "K-GHS requires applicable Korean laws (산업안전보건법, \
                          화학물질관리법 / K-REACH) to be listed in Section 15."
                .into(),
            recommendation: "Add OtherLegislation entries referencing K-REACH registration \
                             status and 산업안전보건법 classification."
                .into(),
        });
    }
}

fn check_taiwan(sds: &SdsRoot, gaps: &mut Vec<ComplianceGap>) {
    // ── Section 1: emergency contact ────────────────────────────────────────
    if !has_emergency_contact(sds) {
        gaps.push(ComplianceGap {
            section: 1,
            field: "Identification.SupplierInformation.EmergencyContact".into(),
            severity: "Major".into(),
            requirement: "CNS 15030 requires emergency contact information including \
                          reference to the National Fire Agency hotline."
                .into(),
            recommendation: "Add EmergencyContact referencing 行政院環境保護署 (EPA) or \
                             消防署 毒化災防救諮詢中心 (0800-073-001)."
                .into(),
        });
    }

    // ── Section 15: Toxic Chemical Substances Act reference ──────────────────
    if !regulatory_mentions_keyword(sds, &["毒性化學物質", "毒性及關注化學物質", "職業安全衛生"])
    {
        gaps.push(ComplianceGap {
            section: 15,
            field: "RegulatoryInformation.OtherLegislation".into(),
            severity: "Advisory".into(),
            requirement: "CNS 15030 §15 should reference applicable Taiwanese law, \
                          including 毒性及關注化學物質管理法 for listed substances."
                .into(),
            recommendation: "Add OtherLegislation entry for 毒性及關注化學物質管理法 \
                             if the substance is on the Taiwan EPA's toxic chemicals list."
                .into(),
        });
    }
}

fn check_japan(sds: &SdsRoot, gaps: &mut Vec<ComplianceGap>) {
    // The items of 労働安全衛生法第57条の2 and 安衛則第34条の2の4 that must be
    // notified. Only presence is checked, not the adequacy of the content.
    let id = sds.identification.as_ref();
    let supplier = id.and_then(|i| i.supplier_information.as_ref());
    let filled = |v: Option<&String>| v.is_some_and(|s| !s.trim().is_empty());
    let contact = supplier.is_some_and(|s| {
        filled(s.company_name.as_ref()) && filled(s.address.as_ref()) && filled(s.phone.as_ref())
    });
    let components = sds
        .composition
        .as_ref()
        .and_then(|c| c.composition_and_concentration.as_ref())
        .is_some_and(|c| !c.is_empty() && c.iter().all(|k| k.concentration.is_some()));
    let use_stated = id.is_some_and(|i| i.use_and_use_advised_against.is_some());
    let checks: [(bool, u8, &str, &str); 9] = [
        (
            contact,
            1,
            "Identification.SupplierInformation",
            "通知者の氏名（名称）・住所・電話番号 (安衛則34条の2の4第1号)",
        ),
        (
            sds.hazard_identification.is_some(),
            2,
            "HazardIdentification",
            "危険性又は有害性の要約 (安衛則34条の2の4第2号)",
        ),
        (
            components,
            3,
            "Composition.CompositionAndConcentration",
            "成分及びその含有量 (安衛法57条の2第1項第2号、含有量は重量%)",
        ),
        (
            sds.first_aid_measures.is_some() || sds.accidental_release_measures.is_some(),
            4,
            "FirstAidMeasures",
            "事故が発生した場合に講ずべき応急の措置 (安衛法57条の2第1項第6号)",
        ),
        (
            sds.handling_and_storage.is_some(),
            7,
            "HandlingAndStorage",
            "貯蔵又は取扱い上の注意 (安衛法57条の2第1項第5号)",
        ),
        (
            sds.physical_chemical_properties.is_some(),
            9,
            "PhysicalChemicalProperties",
            "物理的及び化学的性質 (安衛法57条の2第1項第3号)",
        ),
        (
            sds.stability_reactivity.is_some(),
            10,
            "StabilityReactivity",
            "安定性及び反応性 (安衛則34条の2の4第3号)",
        ),
        (
            use_stated,
            1,
            "Identification.UseAndUseAdvisedAgainst",
            "想定される用途及び使用上の注意 (安衛則34条の2の4第4号)",
        ),
        (
            sds.regulatory_information.is_some(),
            15,
            "RegulatoryInformation",
            "適用される法令 (安衛則34条の2の4第5号)",
        ),
    ];
    for (present, section, field, requirement) in checks {
        if !present {
            gaps.push(gap(
                section,
                field,
                "Major",
                requirement,
                "Add the missing item from the supplier's information.",
            ));
        }
    }
}

fn gap(
    section: u8,
    field: &str,
    severity: &str,
    requirement: &str,
    recommendation: &str,
) -> ComplianceGap {
    ComplianceGap {
        section,
        field: field.into(),
        severity: severity.into(),
        requirement: requirement.into(),
        recommendation: recommendation.into(),
    }
}

fn check_eu(sds: &SdsRoot, gaps: &mut Vec<ComplianceGap>) {
    if !has_supplier_email(sds) {
        gaps.push(gap(
            1,
            "Identification.SupplierInformation.Email",
            "Major",
            "REACH Annex II 1.3 requires an e-mail address for a competent person \
             responsible for the safety data sheet.",
            "Set SupplierInformation.Email.",
        ));
    }
    if !has_emergency_contact(sds) {
        gaps.push(gap(
            1,
            "Identification.SupplierInformation.EmergencyContact",
            "Critical",
            "REACH Annex II 1.4 requires an emergency telephone number.",
            "Add an EmergencyContact entry with a Phone.",
        ));
    }
    if !regulatory_mentions_keyword(sds, &["REACH", "1907/2006", "CLP", "1272/2008"]) {
        gaps.push(gap(
            15,
            "RegulatoryInformation.OtherLegislation",
            "Advisory",
            "REACH Annex II 15.1 asks for the Union provisions that apply to the product.",
            "Name the applicable EU provisions, such as REACH and CLP.",
        ));
    }
}

fn check_us(sds: &SdsRoot, gaps: &mut Vec<ComplianceGap>) {
    if !has_emergency_contact(sds) {
        gaps.push(gap(
            1,
            "Identification.SupplierInformation.EmergencyContact",
            "Critical",
            "29 CFR 1910.1200 Appendix D requires an emergency phone number in Section 1.",
            "Add an EmergencyContact entry with a Phone.",
        ));
    }
    if !has_exposure_limit_reference(sds, &["OSHA", "ACGIH", "PEL", "TLV"]) {
        gaps.push(gap(
            8,
            "ExposureControlPersonalProtection",
            "Advisory",
            "29 CFR 1910.1200 Appendix D lists the OSHA permissible exposure limit and the \
             ACGIH Threshold Limit Value in Section 8, where they exist.",
            "State the OSHA PEL and ACGIH TLV, or that none is established.",
        ));
    }
    // Sections 12 to 15 are not mandatory under OSHA.
}

fn has_supplier_email(sds: &SdsRoot) -> bool {
    sds.identification
        .as_ref()
        .and_then(|id| id.supplier_information.as_ref())
        .and_then(|s| s.email.as_deref())
        .is_some_and(|e| !e.trim().is_empty())
}

// ---------------------------------------------------------------------------
// Field-presence helpers (shared across country checks)
// ---------------------------------------------------------------------------

fn has_emergency_contact(sds: &SdsRoot) -> bool {
    let id = match sds.identification.as_ref() {
        Some(v) => v,
        None => return false,
    };
    // SupplierInformation
    if let Some(si) = &id.supplier_information {
        if si.emergency_contact.as_ref().is_some_and(|cs| {
            cs.iter()
                .any(|c| c.phone.as_ref().is_some_and(|p| !p.is_empty()))
        }) {
            return true;
        }
    }
    // DomesticManufacturerInformation
    if let Some(dmi) = &id.domestic_manufacturer_information {
        if dmi.emergency_contact.as_ref().is_some_and(|cs| {
            cs.iter()
                .any(|c| c.phone.as_ref().is_some_and(|p| !p.is_empty()))
        }) {
            return true;
        }
    }
    false
}

fn has_acute_toxicity_data(sds: &SdsRoot) -> bool {
    sds.toxicological_information.as_ref().is_some_and(|vec| {
        vec.iter().any(|ti| {
            ti.acute_toxicity.as_ref().is_some_and(|at| {
                at.exposure_route
                    .as_ref()
                    .is_some_and(|routes| !routes.is_empty())
            })
        })
    })
}

fn has_exposure_limit_reference(sds: &SdsRoot, keywords: &[&str]) -> bool {
    let ec = match sds.exposure_control_personal_protection.as_ref() {
        Some(v) => v,
        None => return false,
    };
    let Ok(json) = serde_json::to_string(ec) else {
        return false;
    };
    keywords.iter().any(|kw| json.contains(kw))
}

fn regulatory_mentions_keyword(sds: &SdsRoot, keywords: &[&str]) -> bool {
    let ri = match sds.regulatory_information.as_ref() {
        Some(v) => v,
        None => return false,
    };
    let Ok(json) = serde_json::to_string(ri) else {
        return false;
    };
    keywords.iter().any(|kw| json.contains(kw))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::SdsRoot;

    #[test]
    fn china_empty_sds_has_critical_gaps() {
        let sds = SdsRoot::default();
        let report = generate_compliance_diff(&sds, SourceCountry::China);
        assert_eq!(report.target_country, "China");
        assert!(
            report.gap_count >= 2,
            "should have at least emergency contact + regulatory gap"
        );
        let critical: Vec<_> = report
            .gaps
            .iter()
            .filter(|g| g.severity == "Critical")
            .collect();
        assert!(
            !critical.is_empty(),
            "at least one Critical gap expected for empty China SDS"
        );
    }

    #[test]
    fn japan_reports_each_missing_notification_item() {
        use crate::schema::*;
        let sections = |sds: &SdsRoot| -> Vec<u8> {
            generate_compliance_diff(sds, SourceCountry::Japan)
                .gaps
                .iter()
                .map(|g| g.section)
                .collect()
        };
        assert_eq!(sections(&SdsRoot::default()), [1, 2, 3, 4, 7, 9, 10, 1, 15]);
        let sds = SdsRoot {
            regulatory_information: Some(RegulatoryInformation::default()),
            stability_reactivity: Some(StabilityReactivity::default()),
            ..Default::default()
        };
        assert_eq!(sections(&sds), [1, 2, 3, 4, 7, 9, 1]);
    }

    #[test]
    fn eu_and_us_report_their_own_requirements() {
        let empty = SdsRoot::default();
        let fields = |country| -> Vec<(u8, String)> {
            generate_compliance_diff(&empty, country)
                .gaps
                .into_iter()
                .map(|g| (g.section, g.severity))
                .collect()
        };
        assert_eq!(
            fields(SourceCountry::Eu),
            [
                (1, "Major".into()),
                (1, "Critical".into()),
                (15, "Advisory".into())
            ]
        );
        assert_eq!(
            fields(SourceCountry::UnitedStates),
            [(1, "Critical".into()), (8, "Advisory".into())]
        );
    }

    #[test]
    fn korea_empty_sds_has_emergency_gap() {
        let sds = SdsRoot::default();
        let report = generate_compliance_diff(&sds, SourceCountry::Korea);
        assert!(
            report.gaps.iter().any(|g| g.section == 1),
            "Korea should flag missing emergency contact in section 1"
        );
    }
}
