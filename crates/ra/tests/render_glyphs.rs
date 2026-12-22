// One test per file: Slint's platform can be set once per process.

#[test]
fn text_the_model_writes_draws_even_outside_ascii() {
    let mut s = a2ui::Surfaces::default();
    s.apply(r#"{"version":"v0.9.1","createSurface":{"surfaceId":"s","catalogId":"c"}}"#)
        .unwrap();
    s.apply(r#"{"version":"v0.9.1","updateComponents":{"surfaceId":"s","components":[{"id":"root","component":"Text","text":"₹₹₹₹","variant":"h1"}]}}"#)
        .unwrap();
    let (w, h) = (360, 800);
    let frame = ra::still_with(w, h, "", &s.get("s").unwrap().view());
    let lit = frame.iter().filter(|p| p.0 & 0xff > 0x80).count();
    assert!(lit > 300, "the rupee signs are drawn, {lit} bright pixels");
}
