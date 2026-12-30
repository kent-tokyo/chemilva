//! Measured properties and structure checks in `generate`.
use std::collections::HashMap;

use chemilva_mhlw::{
    generate_from_normalized_input, serialize_official_sds, CalculatedIdentityProperties,
    CasResolution, ChemicalIdentityCandidate, ChemicalNormalizationResult, ChemicalNormalizer,
    GenerationResult, NormalizationIssue, NormalizationStatus, ProductInput, UnavailableNormalizer,
};

fn product() -> ProductInput {
    let evidence = |id: &str| {
        serde_json::json!({"id": id, "level": "product_test_report", "reference": "R",
            "applies_to": "finished_product"})
    };
    let value = |value: f64, unit: &str| {
        serde_json::json!([{"value": value, "unit": unit, "method": "OECD",
            "conditions": {"temperature_c": 20.0, "pressure_kpa": 101.3, "atmosphere": "air"},
            "evidence_id": "ev"}])
    };
    let result = serde_json::json!([{"result": "negative", "method": "UN", "evidence_id": "ev"}]);
    serde_json::from_value(serde_json::json!({
        "trade_name": "T",
        "other_names": ["U"],
        "supplier": {"company_name": "C", "address": "A", "phone": "1", "email": "a@example.invalid"},
        "components": [
            {"cas_number": "64-17-5", "name": "Ethanol", "concentration": {"exact": 40, "unit": "%"}},
            {"cas_number": "7732-18-5", "name": "Water", "concentration": {"exact": 40, "unit": "%"}},
            {"name": "Secret", "concentration": {"lower": 1, "upper": 20, "unit": "%"}}
        ],
        "measured_properties": {
            "flash_point": value(12.0, "degC"),
            "boiling_point": value(78.0, "degC"),
            "vapor_pressure": value(5.8, "kPa"),
            "explosive_limits": [{"lower": 3.3, "upper": 19.0, "unit": "vol%", "method": "EN",
                "conditions": {"temperature_c": 20.0, "pressure_kpa": 101.3}, "evidence_id": "ev"}],
            "self_reactivity": result,
            "oxidizing_properties": result,
            "metal_corrosivity": result
        },
        "evidence": [evidence("ev")]
    }))
    .unwrap()
}

fn candidate(cas: &str, smiles: Option<&str>) -> ChemicalIdentityCandidate {
    ChemicalIdentityCandidate {
        cas: cas.into(),
        pubchem_cid: Some(702),
        iupac_name: Some("ethanol".into()),
        molecular_formula: Some("C2H6O".into()),
        smiles: smiles.map(str::to_string),
        connectivity_smiles: Some("CCO".into()),
        inchi_key: None,
    }
}

struct Says(NormalizationStatus, Vec<NormalizationIssue>);

impl ChemicalNormalizer for Says {
    fn normalize(&self, candidate: &ChemicalIdentityCandidate) -> ChemicalNormalizationResult {
        ChemicalNormalizationResult {
            original_smiles: candidate.smiles.clone(),
            canonical_smiles: Some("OCC".into()),
            status: self.0,
            issues: self.1.clone(),
            calculated: CalculatedIdentityProperties::default(),
            screening_alerts: Vec::new(),
        }
    }
}

fn generate(normalizer: &impl ChemicalNormalizer, smiles: Option<&str>) -> GenerationResult {
    let resolved = HashMap::from([
        (
            "64-17-5".to_string(),
            CasResolution::Resolved(candidate("64-17-5", smiles)),
        ),
        (
            "7732-18-5".to_string(),
            CasResolution::Ambiguous(vec![
                candidate("7732-18-5", None),
                candidate("7732-18-5", None),
            ]),
        ),
    ]);
    generate_from_normalized_input(&product(), &resolved, normalizer)
}

fn rules(result: &GenerationResult) -> Vec<&str> {
    result.findings.iter().map(|f| f.rule.as_str()).collect()
}

#[test]
fn every_measured_property_reaches_the_sheet() {
    let result = generate(&UnavailableNormalizer, Some("CCO"));
    let sds = serialize_official_sds(&result).unwrap();
    for text in [
        "Initial boiling point",
        "Lower Explosive Limit",
        "Upper Explosive Limit",
        "negative",
        "kPa",
        "air",
    ] {
        assert!(sds.contains(text), "{text}: {sds}");
    }
    assert!(result.evidence_summary.product_test_evidence >= 7);
}

#[test]
fn a_parsed_structure_writes_canonical_smiles_and_reports_problems() {
    let normalizer = Says(
        NormalizationStatus::ReviewRequired,
        vec![
            NormalizationIssue::FormulaMismatch,
            NormalizationIssue::MultiFragmentStructure,
        ],
    );
    let result = generate(&normalizer, None);
    let found = rules(&result);
    assert!(
        found.contains(&"GEN-STRUCTURE-FORMULA-MISMATCH"),
        "{found:?}"
    );
    assert!(found.contains(&"GEN-STRUCTURE-MULTIFRAGMENT"), "{found:?}");
    let sds = serialize_official_sds(&result).unwrap();
    assert!(sds.contains("OCC"), "{sds}");
    assert!(!sds.contains("C2H6O"), "{sds}");
}

#[test]
fn a_structure_that_cannot_be_used_is_reported_without_smiles() {
    for (status, rule) in [
        (
            NormalizationStatus::MissingStructure,
            Some("GEN-STRUCTURE-MISSING"),
        ),
        (
            NormalizationStatus::InvalidStructure,
            Some("GEN-STRUCTURE-INVALID"),
        ),
        (NormalizationStatus::Ambiguous, None),
    ] {
        let result = generate(&Says(status, Vec::new()), Some("CCO"));
        if let Some(rule) = rule {
            assert!(rules(&result).contains(&rule), "{rule}");
        }
        assert!(!serialize_official_sds(&result).unwrap().contains("OCC"));
    }
}
