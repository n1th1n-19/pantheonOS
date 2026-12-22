// One test per file: Slint's platform can be set once per process.

#[test]
fn a_caption_beside_text_keeps_its_width() {
    let mut s = a2ui::Surfaces::default();
    s.apply(r#"{"version":"v0.9.1","createSurface":{"surfaceId":"s","catalogId":"c"}}"#)
        .unwrap();
    s.apply(r#"{"version":"v0.9.1","updateComponents":{"surfaceId":"s","components":[{"id":"root","component":"Row","children":["t","n"]},{"id":"t","component":"Text","text":"09:00","variant":"caption"},{"id":"n","component":"Text","text":"x"}]}}"#)
        .unwrap();
    let (w, h) = (360, 800);
    let frame = ra::still_with(w, h, "", &s.get("s").unwrap().view());
    // caption grey #9a9893: its blue channel sits well between the black page and the white text
    let grey = frame
        .iter()
        .filter(|p| (0x60..0xb0).contains(&(p.0 & 0xff)))
        .count();
    assert!(grey > 100, "the time is drawn, {grey} grey pixels");
}
