//! A table of a PDF text layer keeps its cells apart.

use chemilva_mhlw::converter::extractor::{extract_text, extract_words};

/// One page in Courier with each string at its own place.
fn pdf(texts: &[(f32, f32, &str)]) -> Vec<u8> {
    let mut content = String::from("BT /F1 10 Tf\n");
    for (x, y, text) in texts {
        content.push_str(&format!("1 0 0 1 {x} {y} Tm ({text}) Tj\n"));
    }
    content.push_str("ET");
    let widths = "600 ".repeat(95);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding \
             /FirstChar 32 /LastChar 126 /Widths [{widths}] >>"
        ),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (n, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", n + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    out
}

#[tokio::test]
async fn columns_are_cells_and_overprinted_text_is_read_once() {
    let filler = "Filler so that the text layer is long enough to be used without OCR.";
    let mut texts = vec![
        (50.0, 780.0, "Section 3: Composition"),
        (50.0, 760.0, "Name"),
        (250.0, 760.0, "CAS No."),
        (400.0, 760.0, "Concentration"),
        // Fake bold: the same text again, barely moved.
        (50.0, 740.0, "Toluene"),
        (50.4, 740.0, "Toluene"),
        // Drawn out of order, and with the amount first.
        (400.0, 720.0, "10 - 20 %"),
        (50.0, 720.0, "Xylene"),
        (250.0, 720.0, "1330-20-7"),
        (250.0, 740.0, "108-88-3"),
        (400.0, 740.0, "< 5 %"),
    ];
    for y in [600.0, 580.0, 560.0] {
        texts.push((50.0, y, filler));
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("table.pdf");
    std::fs::write(&path, pdf(&texts)).unwrap();
    let text = extract_text(&path).await.unwrap();
    assert!(text.contains("Toluene\t108-88-3\t< 5 %"), "{text}");
    assert!(text.contains("Xylene\t1330-20-7\t10 - 20 %"), "{text}");
}

#[tokio::test]
async fn words_carry_their_places() {
    let filler = "Filler so that the text layer is long enough to be used without OCR.";
    let mut texts = vec![(50.0, 740.0, "Toluene"), (250.0, 740.0, "108-88-3")];
    for y in [600.0, 580.0, 560.0] {
        texts.push((50.0, y, filler));
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("table.pdf");
    std::fs::write(&path, pdf(&texts)).unwrap();
    let pages = extract_words(&path).await.unwrap();
    let find = |text: &str| pages[0].words.iter().find(|w| w.text == text).unwrap();
    let (name, cas) = (find("Toluene"), find("108-88-3"));
    assert!(name.r#box[2] < cas.r#box[0]);
    assert_eq!(cas.confidence, None);
}
