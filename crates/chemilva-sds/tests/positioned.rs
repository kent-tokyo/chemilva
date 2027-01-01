use chemilva_sds::{Page, Word, extract_json, extract_pages, lines_from_pages, needs_ocr};
use serde_json::{Value, json};

fn word(text: &str, x: f64, y: f64, confidence: f64) -> Word {
    Word {
        text: text.into(),
        r#box: [x, y, x + 10.0 * text.chars().count() as f64, y + 10.0],
        confidence: Some(confidence),
    }
}

fn sheet(amount_confidence: f64) -> Vec<Page> {
    // Words in no particular order, rows a little uneven.
    vec![Page {
        words: vec![
            word("3.", 0.0, 0.0, 0.99),
            word("Composition/information", 25.0, 0.0, 0.99),
            word("on", 260.0, 0.0, 0.99),
            word("ingredients", 285.0, 0.0, 0.99),
            word("10 - 20 wt%", 500.0, 41.0, amount_confidence),
            word("Component", 0.0, 20.0, 0.99),
            word("CAS No.", 300.0, 20.0, 0.99),
            word("Concentration", 500.0, 21.0, 0.99),
            word("Toluene", 0.0, 40.0, 0.99),
            word("108-88-3", 300.0, 42.0, 0.99),
            word("4.", 0.0, 60.0, 0.99),
            word("First", 25.0, 60.0, 0.99),
            word("aid", 80.0, 60.0, 0.99),
            word("measures", 115.0, 60.0, 0.99),
        ],
    }]
}

#[test]
fn rows_and_cells_are_rebuilt_from_positions() {
    let (lines, positions) = lines_from_pages(&sheet(0.99)).unwrap();
    assert_eq!(lines[2].text, "Toluene\t108-88-3\t10 - 20 wt%");
    assert_eq!(positions[2].page, 1);
    assert_eq!(positions[2].r#box[0], 0.0);
}

#[test]
fn a_component_is_read_and_points_back_to_its_row() {
    let (found, positions) = extract_pages(&sheet(0.99), None).unwrap();
    assert_eq!(found.components.len(), 1, "{found:?}");
    let c = &found.components[0];
    assert_eq!(c.cas.value.as_deref(), Some("108-88-3"));
    assert_eq!(positions[c.sources[0].index].r#box[1], 40.0);
    assert_eq!(found.draft().components.len(), 1);
}

#[test]
fn a_doubtful_word_keeps_the_component_out_of_the_draft() {
    let (found, _) = extract_pages(&sheet(0.4), None).unwrap();
    assert!(found.components[0].reasons.contains(&"low_confidence"));
    let draft = found.draft();
    assert!(draft.components.is_empty());
    assert_eq!(draft.excluded[0].reason, "low_confidence");
}

#[test]
fn json_takes_pages() {
    let input = json!({"pages": sheet(0.99)});
    let out: Value =
        serde_json::from_str(&extract_json(&input.to_string(), None).unwrap()).unwrap();
    assert_eq!(out["positions"][2]["page"], 1);
    assert_eq!(out["components"][0]["cas"]["value"], "108-88-3");
}

#[test]
fn bad_positions_are_refused() {
    let mut pages = sheet(0.99);
    pages[0].words[0].confidence = Some(2.0);
    assert!(lines_from_pages(&pages).is_err());
}

#[test]
fn a_thin_or_garbled_text_layer_needs_recognition() {
    assert!(needs_ocr(""));
    assert!(needs_ocr(&"\u{fffd}".repeat(80)));
    assert!(!needs_ocr(&"Toluene 108-88-3 10 - 20 % ".repeat(5)));
}
