// One test per file: Slint's platform can be set once per process.

#[test]
fn a_card_draws_on_its_own_background_below_the_clock() {
    let mut s = a2ui::Surfaces::default();
    s.apply(r#"{"version":"v0.9.1","createSurface":{"surfaceId":"s","catalogId":"c"}}"#)
        .unwrap();
    s.apply(
        &serde_json::json!({"version":"v0.9.1","updateComponents":{"surfaceId":"s","components":[
            {"id":"root","component":"Card","child":"t"},
            {"id":"t","component":"Text","text":"Standup at nine"}]}})
        .to_string(),
    )
    .unwrap();
    let (w, h) = (360, 800);
    let frame = ra::still_with(w, h, "12:34", &s.get("s").unwrap().view());
    let card = frame.iter().filter(|p| p.0 == ra::CARD).count();
    assert!(card > 5_000, "card background drawn, {card} pixels");
    assert_eq!(frame[0].0, 0xff00_0000, "the screen background stays black");
    let lit = frame.iter().filter(|p| p.0 & 0xff > 0x80).count();
    assert!(lit > 500, "clock and text drawn, {lit} bright pixels");
}
