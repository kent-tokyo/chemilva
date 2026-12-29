//! A type reached through `chemilva` is the child crate's type.

#[test]
#[cfg(feature = "regulatory")]
fn regulatory_types_are_the_same() {
    let id: chemilva_regulatory::Identifier =
        chemilva::regulatory::Identifier::Cas("71-43-2".into());
    let _: chemilva::core::Identifier = id;
}

#[test]
#[cfg(feature = "sds")]
fn sds_outcomes_are_the_same() {
    let outcome: chemilva_sds::Outcome = chemilva::sds::Outcome::Failed;
    let _: chemilva::sds::Outcome = outcome;
}

#[test]
#[cfg(feature = "classify")]
fn classify_types_are_the_same() {
    let rule: chemilva_classify::RuleBook = chemilva::classify::RuleBook::Clp;
    let _: chemilva::classify::RuleBook = rule;
}

#[test]
#[cfg(feature = "regulatory")]
fn percent_is_the_core_type() {
    let p: chemilva::core::Percent = "0.3".parse().unwrap();
    let _: chemilva::regulatory::mixture::Percent = p;
}

#[test]
#[cfg(feature = "ghs")]
fn ghs_types_are_the_same() {
    let same = |c: chemilva_ghs::Catalog| -> chemilva::ghs::Catalog { c };
    let _ = same;
}

#[test]
#[cfg(feature = "transport")]
fn transport_types_are_the_same() {
    let same =
        |a: chemilva_transport::jp_road::Amount| -> chemilva::transport::jp_road::Amount { a };
    let _ = same;
}
