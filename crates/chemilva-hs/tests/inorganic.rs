//! Chapter 28 lines read from a structure. Expected codes come from the wording
//! of the lines in the bundled table, not from the program.
#![cfg(feature = "structure")]
use chemilva_hs::{Direction, Estimator, Product, Status, Suggestion, Table};

fn suggest(smiles: &str, kind: &str) -> Suggestion {
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    let product: Product = serde_json::from_value(serde_json::json!({
        "smiles": smiles, "composition": {"kind": kind},
        "direction": "import", "as_of": "2026-12-28",
    }))
    .unwrap();
    estimator.suggest(&product).unwrap()
}

#[rustfmt::skip]
const LINES: &[(&str, &str)] = &[
    // Elements
    ("ClCl", "280110"), ("BrBr", "280130"), ("[Ar]", "280421"), ("[He]", "280429"),
    ("[Na]", "280511"), ("[Ca]", "280512"), ("[K]", "280519"), ("[Nd]", "280530"), ("[Hg]", "280540"),
    // Acids and oxides of non-metals, drawn either way
    ("Cl", "280610"), ("[H+].[Cl-]", "280610"), ("OS(Cl)(=O)=O", "280620"), ("OS(O)(=O)=O", "280700"),
    ("O[N+](=O)[O-]", "280800"), ("O[N+]([O-])=O", "280800"), ("OP(O)(O)=O", "280920"),
    ("OP(=O)(O)OP(=O)(O)O", "280920"), ("OB(O)O", "281000"), ("O=BOB=O", "281000"),
    ("F", "281111"), ("C#N", "281112"), ("Br", "281119"), ("OCl(=O)(=O)=O", "281119"),
    ("NS(O)(=O)=O", "281119"), ("O=C=O", "281121"), ("O=[Si]=O", "281122"), ("[C-]#[O+]", "281129"),
    ("O=S=O", "281129"),
    // Halides and sulphides of non-metals
    ("ClC(Cl)=O", "281211"), ("ClP(Cl)(Cl)=O", "281212"), ("ClP(Cl)Cl", "281213"),
    ("ClP(Cl)(Cl)(Cl)Cl", "281214"), ("ClSSCl", "281215"), ("ClSCl", "281216"), ("ClS(Cl)=O", "281217"),
    ("Cl[Si](Cl)(Cl)Cl", "281219"), ("FB(F)F", "281290"), ("FS(F)(F)(F)(F)F", "281290"),
    ("S=C=S", "281310"),
    // Bases, oxides and hydroxides
    ("N", "281410"), ("[K+].[OH-]", "281520"), ("[Na+].[Na+].[O-][O-]", "281530"),
    ("[Mg+2].[OH-].[OH-]", "281610"), ("O[Mg]O", "281610"), ("[Ba]=O", "281640"), ("[Ba+2].[O-][O-]", "281640"),
    ("[Zn]=O", "281700"), ("[O-2].[Zn+2]", "281700"), ("O=[Al]O[Al]=O", "281820"), ("O[Al](O)O", "281830"),
    ("O=[Cr](=O)=O", "281910"), ("O=[Cr]O[Cr]=O", "281990"), ("O=[Mn]=O", "282010"), ("[Mn]=O", "282090"),
    ("O=[Fe]O[Fe]=O", "282110"), ("[Co]=O", "282200"), ("O=[Ti]=O", "282300"), ("[Pb]=O", "282410"),
    ("O=[Pb]=O", "282490"), ("NN", "282510"), ("NO", "282510"), ("[NH3+]O.[Cl-]", "282510"),
    ("[Li+].[OH-]", "282520"), ("O=[V](=O)O[V](=O)=O", "282530"), ("[Ni]=O", "282540"), ("[Cu]=O", "282550"),
    ("[Cu]O[Cu]", "282550"), ("O=[Zr]=O", "282560"), ("O=[Mo](=O)=O", "282570"), ("O=[Sb]O[Sb]=O", "282580"),
    ("[Ca+2].[OH-].[OH-]", "282590"), ("O=[Sn]=O", "282590"), ("O=[W](=O)=O", "282590"),
    // Halides
    ("F[Al](F)F", "282612"), ("[Na+].[F-]", "282619"),
    ("[Na+].[Na+].[Na+].F[Al-3](F)(F)(F)(F)F", "282630"), ("[K+].[K+].F[Si-2](F)(F)(F)(F)F", "282690"),
    ("[Li+].F[P-](F)(F)(F)(F)F", "282690"), ("[NH4+].[Cl-]", "282710"), ("[Ca+2].[Cl-].[Cl-]", "282720"),
    ("[Cl-].[Cl-].[Ca+2].O.O", "282720"), ("Cl[Mg]Cl", "282731"), ("Cl[Al](Cl)Cl", "282732"),
    ("Cl[Ni]Cl", "282735"), ("[Fe+3].[Cl-].[Cl-].[Cl-]", "282739"), ("Cl[Ti](Cl)(Cl)Cl", "282739"),
    ("[Cu+2].[Cu+2].[OH-].[OH-].[OH-].[Cl-]", "282741"), ("O=[Bi]Cl", "282749"), ("[K+].[Br-]", "282751"),
    ("Br[Zn]Br", "282759"), ("[K+].[I-]", "282760"),
    ("[Ca+2].Cl[O-].Cl[O-]", "282810"), ("[Na+].[O-]Cl", "282890"), ("[Na+].[O-]Cl=O", "282890"),
    ("[Na+].[O-]Cl(=O)=O", "282911"), ("[K+].[O-]Cl(=O)=O", "282919"), ("[K+].[O-]Cl(=O)(=O)=O", "282990"),
    // Sulphur salts
    ("[Na+].[Na+].[S-2]", "283010"), ("[Na+].[SH-]", "283010"), ("[Zn]=S", "283090"),
    ("[Na+].[Na+].[O-]S(=O)S(=O)[O-]", "283110"), ("[Na+].[Na+].[O-]S(=O)[O-]", "283210"),
    ("[K+].[K+].[O-]S(=O)S(=O)(=O)[O-]", "283220"), ("[Na+].[Na+].[O-]S(=O)(=O)[S-]", "283230"),
    ("[Na+].[Na+].[O-]S(=O)(=O)[O-]", "283311"), ("[Na+].OS(=O)(=O)[O-]", "283319"),
    ("[Mg+2].[O-]S(=O)(=O)[O-].O.O.O.O.O.O.O", "283321"),
    ("[Al+3].[Al+3].[O-]S(=O)(=O)[O-].[O-]S(=O)(=O)[O-].[O-]S(=O)(=O)[O-]", "283322"),
    ("[Ni+2].[O-]S(=O)(=O)[O-]", "283324"), ("[Ba+2].[O-]S(=O)(=O)[O-]", "283327"),
    ("[Fe+2].[O-]S(=O)(=O)[O-]", "283329"), ("[K+].[Al+3].[O-]S(=O)(=O)[O-].[O-]S(=O)(=O)[O-]", "283330"),
    ("[K+].[K+].[O-]S(=O)(=O)OOS(=O)(=O)[O-]", "283340"),
    // Nitrogen, phosphorus and carbon salts
    ("[Na+].[O-]N=O", "283410"), ("[K+].[O-][N+](=O)[O-]", "283421"), ("[Mg+2].[O-][N+](=O)[O-].[O-][N+](=O)[O-]", "283429"),
    ("[Na+].[O-][PH2]=O", "283510"), ("[Na+].[Na+].[O-][PH](=O)[O-]", "283510"), ("[Na+].OP(O)(=O)[O-]", "283522"),
    ("[Na+].[Na+].[Na+].[O-]P([O-])(=O)[O-]", "283529"), ("[K+].OP(O)(=O)[O-]", "283524"),
    ("[Ca+2].OP(=O)([O-])[O-]", "283525"), ("[Ca+2].OP(O)(=O)[O-].OP(O)(=O)[O-]", "283526"),
    ("[Na+].[Na+].[Na+].[Na+].[Na+].[O-]P(=O)([O-])OP(=O)([O-])OP(=O)([O-])[O-]", "283531"),
    ("[Na+].[Na+].[Na+].[Na+].[O-]P(=O)([O-])OP(=O)([O-])[O-]", "283539"),
    ("[Na+].[Na+].[O-]C(=O)[O-]", "283620"), ("[Na+].OC(=O)[O-]", "283630"), ("[K+].OC(=O)[O-]", "283640"),
    ("[Ca+2].[O-]C(=O)[O-]", "283650"), ("[Ba+2].[O-]C(=O)[O-]", "283660"), ("[Li+].[Li+].[O-]C(=O)[O-]", "283691"),
    ("[Sr+2].[O-]C(=O)[O-]", "283692"), ("[Mg+2].[O-]C(=O)[O-]", "283699"),
    ("[Na+].[Na+].[Na+].[Na+].[O-]C(=O)[O-].[O-]C(=O)[O-].OO.OO.OO", "283699"),
    ("[Na+].[C-]#N", "283711"), ("[K+].[C-]#N", "283719"),
    ("[K+].[K+].[K+].[K+].[Fe+2].[C-]#N.[C-]#N.[C-]#N.[C-]#N.[C-]#N.[C-]#N", "283720"),
    // Silicates, borates, oxometallates
    ("[Na+].[Na+].[O-][Si](=O)[O-]", "283911"), ("[Na+].[Na+].[Na+].[Na+].[O-][Si]([O-])([O-])[O-]", "283919"),
    ("[Ca+2].[O-][Si](=O)[O-]", "283990"), ("[Na+].[Na+].[O-]B1OB2OB([O-])OB(O1)O2", "284011"),
    ("[Na+].[Na+].[O-]B1OB2OB([O-])OB(O1)O2.O.O.O.O.O", "284019"), ("[Na+].[O-]B=O", "284020"),
    ("[Na+].[Na+].[O-][Cr](=O)(=O)O[Cr](=O)(=O)[O-]", "284130"), ("[K+].[K+].[O-][Cr](=O)(=O)[O-]", "284150"),
    ("[K+].[O-][Mn](=O)(=O)=O", "284161"), ("[Na+].[O-][Mn](=O)(=O)=O", "284169"),
    ("[Na+].[Na+].[O-][Mo](=O)(=O)[O-]", "284170"), ("[Na+].[Na+].[O-][W](=O)(=O)[O-]", "284180"),
    ("[NH4+].[O-][V](=O)=O", "284190"), ("[Ba+2].[O-][Ti](=O)[O-]", "284190"),
    ("[Na+].[S-]C#N", "284290"),
    // Headings that go by element, organic or not
    ("[Ag+].[O-][N+](=O)[O-]", "284321"), ("[Ag]Cl", "284329"), ("[Ag+].CC(=O)[O-]", "284329"),
    ("Cl[Au](Cl)Cl", "284330"), ("N[Pt](N)(Cl)Cl", "284390"), ("[U]", "2844"), ("O=[Ce]=O", "284610"),
    ("[Y+3].[Cl-].[Cl-].[Cl-]", "284690"), ("Cl[Hg]Cl", "285210"), ("CC(=O)O[Hg]c1ccccc1", "285210"),
    // The rest
    ("OO", "284700"), ("[Ca+2].[C-]#[C-]", "284910"), ("[C-]#[Si+]", "284920"), ("[NaH]", "285000"),
    ("[Li+].[AlH4-]", "285000"), ("[Na+].[BH4-]", "285000"), ("[Na+].[N-]=[N+]=[N-]", "285000"), ("[Al]#N", "285000"),
    ("[SiH4]", "285000"), ("O", "285390"), ("ClC#N", "285310"), ("[Al]#P", "285390"),
];

#[test]
fn lines_follow_the_wording_of_the_table() {
    let mut wrong = Vec::new();
    for (smiles, code) in LINES {
        let result = suggest(smiles, "substance");
        let found: Vec<_> = result.candidates.iter().map(|c| c.code.as_str()).collect();
        if found != [*code] {
            wrong.push(format!(
                "{smiles}: {found:?}, not {code} {:?}",
                result.notes
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn water_as_solvent_moves_only_the_lines_that_say_so() {
    for (smiles, code) in [
        ("[Na+].[OH-]", "281512"),
        ("N", "281420"),
        ("[NH4+].[OH-]", "281420"),
        ("[Ca+2].[OH-].[OH-]", "282590"),
    ] {
        let result = suggest(smiles, "aqueous_solution");
        assert_eq!(result.candidates[0].code.as_str(), code, "{smiles}");
    }
    assert_eq!(
        suggest("[Na+].[OH-]", "substance").candidates[0]
            .code
            .as_str(),
        "281511"
    );
}

#[test]
fn goods_of_other_chapters_and_unknown_salts_get_no_candidate() {
    for (smiles, reason) in [
        ("[Na+].[Cl-]", "25.01"),
        ("[Mg]=O", "25.19"),
        ("[NH4+].[O-][N+](=O)[O-]", "31.02"),
        ("[Na+].[O-][N+](=O)[O-]", "31.02"),
        ("[NH4+].[NH4+].[O-]S(=O)(=O)[O-]", "31.02"),
        ("[K+].[Cl-]", "31.04"),
        ("[K+].[K+].[O-]S(=O)(=O)[O-]", "31.04"),
        ("[NH4+].OP(O)(=O)[O-]", "31.05"),
        ("[Ag]", "chapter 71"),
        ("[Cu]", "section XV"),
        ("[2H]O[2H]", "28.45"),
        ("[Ca+2].[Mg+2].[O-]C(=O)[O-].[O-]C(=O)[O-]", "double"),
        (
            "[NH4+].[NH4+].[Fe+2].[O-]S(=O)(=O)[O-].[O-]S(=O)(=O)[O-]",
            "double",
        ),
        ("[Na+].[Cl-].[K+].[Br-]", "several anions"),
        ("[Na+].OC(=O)[O-].[Na+].[Na+].[O-]C(=O)[O-]", "together"),
        ("[Cu+2]", "ion"),
        ("[Cl-].[Cl-].[Cu+2].N.N.N.N", "complex"),
        ("[Ga]#[As]", "do not read"),
        ("[K+].[Zn+2].[F-].[F-].[F-]", "double"),
    ] {
        let result = suggest(smiles, "substance");
        assert!(
            result.candidates.is_empty(),
            "{smiles}: {:?}",
            result.candidates[0].code
        );
        assert_eq!(result.status, Status::Unknown);
        assert!(
            result.notes.iter().any(|n| n.detail.contains(reason)),
            "{smiles}: {:?}",
            result.notes
        );
    }
}

#[test]
fn a_formula_supports_or_contradicts_the_named_line() {
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    let status = |smiles: &str| {
        let product = serde_json::from_value(serde_json::json!({
            "cas": "1310-73-2", "smiles": smiles, "composition": {"kind": "aqueous_solution"},
            "direction": "import", "as_of": "2026-12-28",
        }))
        .unwrap();
        estimator.suggest(&product).unwrap().status
    };
    assert_eq!(status("[Na+].[OH-]"), Status::SingleCandidate);
    assert_eq!(status("[K+].[Br-]"), Status::ConflictingEvidence);
}

#[test]
fn organic_goods_still_go_to_chapter_29() {
    for (smiles, heading) in [
        ("ClC(Cl)(Cl)Cl", "2903"),
        ("[Na+].CC(=O)[O-]", "2915"),
        ("[Na+].[O-]C=O", "2915"),
        ("CC#N", "2926"),
        ("COC(=O)OC", "2920"),
    ] {
        let result = suggest(smiles, "substance");
        assert!(
            result.candidates[0].code.as_str().starts_with(heading),
            "{smiles}"
        );
    }
}
